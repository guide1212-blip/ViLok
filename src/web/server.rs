use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::thread;

const PLAYGROUND_CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; worker-src 'self'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; frame-ancestors 'none';";
const WEBSITE_CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; worker-src 'self'; frame-src 'self'; connect-src 'self'; img-src 'self' data:; base-uri 'none';";

fn mime_type(path: &Path) -> &'static str {
    match path.extension().and_then(|ext| ext.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "wasm" => "application/wasm",
        "json" => "application/json; charset=utf-8",
        "xml" => "application/xml; charset=utf-8",
        "svg" => "image/svg+xml",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn safe_relative(url_path: &str) -> Option<PathBuf> {
    if url_path.contains('\\') || url_path.contains('\0') {
        return None;
    }
    let mut relative = PathBuf::new();
    let trimmed = url_path.trim_start_matches('/');
    if trimmed.is_empty() {
        relative.push("index.html");
        return Some(relative);
    }
    for component in Path::new(trimmed).components() {
        match component {
            Component::Normal(part) => {
                if part.to_string_lossy().contains(':') {
                    return None;
                }
                relative.push(part);
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    if relative.as_os_str().is_empty() {
        relative.push("index.html");
    }
    Some(relative)
}

fn status_line(status: u16) -> &'static str {
    match status {
        200 => "200 OK",
        404 => "404 Not Found",
        405 => "405 Method Not Allowed",
        _ => "500 Internal Server Error",
    }
}

fn send_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    csp: Option<&str>,
    body: &[u8],
    head_only: bool,
) {
    let mut headers = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n",
        status_line(status),
        content_type,
        body.len()
    );
    if let Some(csp_value) = csp {
        headers.push_str(&format!("Content-Security-Policy: {csp_value}\r\n"));
    }
    headers.push_str("\r\n");
    let _ = stream.write_all(headers.as_bytes());
    if !head_only {
        let _ = stream.write_all(body);
    }
    let _ = stream.flush();
}

fn handle_connection(mut stream: TcpStream, dist_dir: &Path, website: bool) {
    let mut buffer = Vec::with_capacity(1024);
    let mut chunk = [0_u8; 1024];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => {
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|window| window == b"\r\n\r\n")
                    || buffer.len() >= 16 * 1024
                {
                    break;
                }
            }
            Err(_) => return,
        }
    }
    let request = String::from_utf8_lossy(&buffer);
    let Some(first_line) = request.lines().next() else {
        return;
    };
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");
    let head_only = method == "HEAD";
    if method != "GET" && !head_only {
        send_response(
            &mut stream,
            405,
            "text/plain; charset=utf-8",
            None,
            b"Method not allowed",
            false,
        );
        return;
    }
    let csp = if website { WEBSITE_CSP } else { PLAYGROUND_CSP };
    let url_path = target.split(['?', '#']).next().unwrap_or("/");
    let Some(relative) = safe_relative(url_path) else {
        send_not_found(&mut stream, dist_dir, website, head_only, csp);
        return;
    };
    let mut candidate = dist_dir.join(relative);
    if candidate.is_dir() {
        candidate = candidate.join("index.html");
    }
    let canonical_dist = match fs::canonicalize(dist_dir) {
        Ok(path) => path,
        Err(_) => {
            send_not_found(&mut stream, dist_dir, website, head_only, csp);
            return;
        }
    };
    let canonical_candidate = fs::canonicalize(&candidate).ok();
    let is_inside = canonical_candidate
        .as_ref()
        .is_some_and(|path| path.starts_with(&canonical_dist) && path.is_file());
    if !is_inside {
        send_not_found(&mut stream, dist_dir, website, head_only, csp);
        return;
    }
    let Some(path) = canonical_candidate else {
        send_not_found(&mut stream, dist_dir, website, head_only, csp);
        return;
    };
    match fs::read(&path) {
        Ok(body) => send_response(
            &mut stream,
            200,
            mime_type(&path),
            Some(csp),
            &body,
            head_only,
        ),
        Err(_) => send_not_found(&mut stream, dist_dir, website, head_only, csp),
    }
}

fn send_not_found(
    stream: &mut TcpStream,
    dist_dir: &Path,
    website: bool,
    head_only: bool,
    csp: &str,
) {
    if website {
        let body = fs::read(dist_dir.join("404.html"))
            .unwrap_or_else(|_| b"<h1>Page not found</h1>".to_vec());
        send_response(
            stream,
            404,
            "text/html; charset=utf-8",
            Some(csp),
            &body,
            head_only,
        );
    } else {
        send_response(
            stream,
            404,
            "text/plain; charset=utf-8",
            Some(csp),
            b"Not found",
            head_only,
        );
    }
}

pub fn serve(dist_dir: &Path, port: u16, website: bool) -> Result<(), String> {
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|err| format!("Could not bind 127.0.0.1:{port}: {err}"))?;
    let label = if website {
        "ViLok Website"
    } else {
        "ViLok Playground"
    };
    println!(
        "{label} serving {} at http://127.0.0.1:{port}",
        dist_dir.display()
    );
    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                let dist = dist_dir.to_path_buf();
                thread::spawn(move || handle_connection(stream, &dist, website));
            }
            Err(err) => eprintln!("Connection error: {err}"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_relative_maps_roots_and_blocks_parent_paths() {
        assert_eq!(safe_relative("/"), Some(PathBuf::from("index.html")));
        assert_eq!(safe_relative("///"), Some(PathBuf::from("index.html")));
        assert_eq!(
            safe_relative("/docs/guide/"),
            Some(PathBuf::from("docs").join("guide"))
        );
        assert_eq!(
            safe_relative("/docs/./guide"),
            Some(PathBuf::from("docs").join("guide"))
        );
        assert_eq!(safe_relative("/../secret"), None);
        assert_eq!(safe_relative("/a/../../b"), None);
        assert_eq!(safe_relative("/a/.."), None);
        assert_eq!(safe_relative("/C:/Windows"), None);
    }

    #[test]
    fn mime_types_cover_static_site_assets() {
        assert_eq!(
            mime_type(Path::new("index.html")),
            "text/html; charset=utf-8"
        );
        assert_eq!(mime_type(Path::new("vilok.wasm")), "application/wasm");
        assert_eq!(
            mime_type(Path::new("site.js")),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(mime_type(Path::new("logo.svg")), "image/svg+xml");
        assert_eq!(mime_type(Path::new("data.bin")), "application/octet-stream");
    }
}
