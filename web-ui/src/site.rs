use crate::dom::window;
use crate::dom::*;
use std::cell::RefCell;
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::*;

#[derive(Clone)]
struct Entry {
    url: String,
    title: String,
    summary: String,
    category: String,
    keywords: String,
}
thread_local! {static INDEX: RefCell<Option<Vec<Entry>>>=const{RefCell::new(None)};}

async fn search_index() -> Result<Vec<Entry>, JsValue> {
    if let Some(index) = INDEX.with(|s| s.borrow().clone()) {
        return Ok(index);
    }
    let res: Response = JsFuture::from(window().fetch_with_str("/search-index.json"))
        .await?
        .dyn_into()?;
    if !res.ok() {
        return Err(JsValue::from_str("Search index could not load."));
    }
    let raw = JsFuture::from(res.json()?).await?;
    if !js_sys::Array::is_array(&raw) {
        return Err(JsValue::from_str("Search index was invalid."));
    }
    let entries = js_sys::Array::from(&raw)
        .iter()
        .filter_map(|v| {
            let url = string(&v, "url");
            // Only root-relative internal routes supplied by the static Rust index.
            if !url.starts_with('/') || url.starts_with("//") || url.contains('\\') {
                return None;
            }
            Some(Entry {
                url,
                title: string(&v, "title"),
                summary: string(&v, "summary"),
                category: string(&v, "category"),
                keywords: string(&v, "keywords"),
            })
        })
        .collect::<Vec<_>>();
    INDEX.with(|s| *s.borrow_mut() = Some(entries.clone()));
    Ok(entries)
}
fn search() {
    spawn_local(async {
        let result = search_index().await;
        let results = get("searchResults");
        clear(&results);
        let q = input("searchInput").value().trim().to_lowercase();
        match result {
            Ok(entries) => {
                let entries = entries
                    .iter()
                    .filter(|item| {
                        q.is_empty()
                            || format!("{} {} {}", item.title, item.summary, item.keywords)
                                .to_lowercase()
                                .contains(&q)
                    })
                    .take(12)
                    .collect::<Vec<_>>();
                if entries.is_empty() {
                    append(
                        &results,
                        &element("p", "search-item-meta", "No matching pages found."),
                    );
                }
                for e in entries {
                    let link = element("a", "search-item", "");
                    attr(&link, "href", &e.url);
                    append(&link, &element("div", "search-item-title", &e.title));
                    append(
                        &link,
                        &element(
                            "div",
                            "search-item-meta",
                            &format!("{} - {}", e.category, e.summary),
                        ),
                    );
                    append(&results, &link);
                }
            }
            Err(_) => append(
                &results,
                &element("p", "search-item-meta", "Search could not load. Try again."),
            ),
        }
    });
}
fn open_search() {
    if let Some(backdrop) = optional("searchBackdrop") {
        backdrop.set_hidden(false);
        let _ = input("searchInput").focus();
        search();
    }
}
fn close_search() {
    if let Some(backdrop) = optional("searchBackdrop") {
        backdrop.set_hidden(true);
        if let Some(btn) = optional("searchToggle") {
            let _ = btn.focus();
        }
    }
}
fn gallery_filter() {
    let q = optional("exampleSearch")
        .map(|v| v.unchecked_into::<HtmlInputElement>().value())
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let cat = optional("exampleCategory")
        .map(|v| v.unchecked_into::<HtmlSelectElement>().value())
        .unwrap_or_else(|| "all".into());
    for card in all("[data-example-card]") {
        let matches = q.is_empty()
            || card
                .get_attribute("data-search-text")
                .unwrap_or_default()
                .to_lowercase()
                .contains(&q);
        let category =
            cat == "all" || card.get_attribute("data-category").as_deref() == Some(cat.as_str());
        card.unchecked_into::<HtmlElement>()
            .set_hidden(!(matches && category));
    }
}
pub fn start() {
    theme("vilok-site-theme");
    if let Some(t) = optional("themeToggle") {
        event(&t, "click", |_| toggle_theme("vilok-site-theme"));
    }
    if let (Some(btn), Some(nav)) = (optional("menuToggle"), optional("navLinks")) {
        let menu = btn.clone();
        event(&btn, "click", move |_| {
            let open = nav.class_list().toggle("open").unwrap_or(false);
            attr(&menu, "aria-expanded", &open.to_string());
        });
    }
    event(&document(), "click", |e| {
        if let Some(btn) = closest(&e, "[data-copy]") {
            let val = btn
                .get_attribute("data-copy-text")
                .filter(|v| !v.is_empty())
                .or_else(|| {
                    btn.closest(".code-block")
                        .ok()
                        .flatten()?
                        .query_selector("code")
                        .ok()
                        .flatten()?
                        .text_content()
                })
                .unwrap_or_default();
            let before = btn.text_content().unwrap_or_default();
            copy(val, move |ok| {
                if ok {
                    temporarily(btn, "Copied!", before);
                } else {
                    btn.set_text_content(Some("Copy manually"));
                }
            });
        } else if let Some(btn) = closest(&e, "[data-download-code]") {
            let name = btn
                .get_attribute("data-filename")
                .unwrap_or_else(|| "program.vilok".into());
            let val = btn
                .get_attribute("data-download-code")
                .filter(|v| !v.is_empty())
                .or_else(|| {
                    btn.closest(".card")
                        .ok()
                        .flatten()?
                        .query_selector("code")
                        .ok()
                        .flatten()?
                        .text_content()
                })
                .unwrap_or_default();
            download(&name, &val);
        }
    });
    if let Some(btn) = optional("searchToggle") {
        event(&btn, "click", |_| open_search());
    }
    if let Some(btn) = optional("searchClose") {
        event(&btn, "click", |_| close_search());
    }
    if let Some(b) = optional("searchBackdrop") {
        let el = b.clone();
        event(&b, "click", move |e| {
            if e.target()
                .is_some_and(|t| t == *el.unchecked_ref::<EventTarget>())
            {
                close_search();
            }
        });
    }
    if let Some(i) = optional("searchInput") {
        event(&i, "input", |_| search());
    }
    event(&document(), "keydown", |e| {
        let k: KeyboardEvent = e.unchecked_into();
        if (k.ctrl_key() || k.meta_key()) && k.key().eq_ignore_ascii_case("k") {
            k.prevent_default();
            open_search();
        } else if k.key() == "Escape" && optional("searchBackdrop").is_some_and(|x| !x.hidden()) {
            close_search();
        }
    });
    if let Some(i) = optional("exampleSearch") {
        event(&i, "input", |_| gallery_filter());
    }
    if let Some(i) = optional("exampleCategory") {
        event(&i, "change", |_| gallery_filter());
    }
    if let Some(frame) = all(".playground-frame").into_iter().next() {
        let frame: HtmlIFrameElement = frame.unchecked_into();
        let base = frame
            .get_attribute("data-src")
            .unwrap_or_else(|| "/playground-app/index.html".into());
        let query = params();
        let forward = UrlSearchParams::new().expect("URL query");
        if let Some(ex) = query.get("example").filter(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        }) {
            forward.set("example", &ex);
        }
        if let Some(lesson) = query
            .get("lesson")
            .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        {
            forward.set("lesson", &lesson);
        }
        let qs = forward.to_string().as_string().unwrap_or_default();
        frame.set_src(&if qs.is_empty() {
            base
        } else {
            format!("{base}?{qs}")
        });
    }
    if let Some(hint) = optional("detectedOs") {
        let ua = window()
            .navigator()
            .user_agent()
            .unwrap_or_default()
            .to_lowercase();
        let label = if ua.contains("win") {
            "Windows"
        } else if ua.contains("mac") {
            "macOS"
        } else if ua.contains("linux") {
            "Linux"
        } else {
            "your operating system"
        };
        hint.set_text_content(Some(&format!(
            "Detected locally: {label}. You can choose any platform below."
        )));
    }
}
