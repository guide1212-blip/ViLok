use std::fs;
use std::io;
use std::path::PathBuf;

use cap_std::ambient_authority;
use cap_std::fs::Dir;

struct TempRoot(PathBuf);

impl TempRoot {
    fn new() -> io::Result<Self> {
        let base = std::env::temp_dir();
        for suffix in 0..100 {
            let path = base.join(format!(
                "vilok-cap-std-proof-{}-{suffix}",
                std::process::id()
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Could not create a unique disposable test root.",
        ))
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("remove only the disposable root created by this test");
    }
}

#[test]
fn cap_std_directory_handle_scopes_positive_read_and_parent_traversal() -> io::Result<()> {
    use std::io::Read;

    let temp = TempRoot::new()?;
    let root = temp.0.join("approved");
    let outside = temp.0.join("outside");
    fs::create_dir(&root)?;
    fs::create_dir(&outside)?;
    fs::write(root.join("inside.txt"), b"safe in-root bytes")?;
    fs::write(outside.join("sentinel.txt"), b"synthetic outside sentinel")?;
    let capability = Dir::open_ambient_dir(&root, ambient_authority())?;

    let mut file = capability.open("inside.txt")?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    assert_eq!(bytes, b"safe in-root bytes");
    assert!(capability.open("../outside/sentinel.txt").is_err());
    assert_eq!(
        fs::read(outside.join("sentinel.txt"))?,
        b"synthetic outside sentinel"
    );
    Ok(())
}
