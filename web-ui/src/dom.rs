use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::*;

pub fn window() -> Window {
    web_sys::window().expect("browser window")
}
pub fn document() -> Document {
    window().document().expect("browser document")
}
pub fn get(id: &str) -> HtmlElement {
    document()
        .get_element_by_id(id)
        .expect("required UI element")
        .unchecked_into()
}
pub fn optional(id: &str) -> Option<HtmlElement> {
    document().get_element_by_id(id).map(JsCast::unchecked_into)
}
pub fn root() -> HtmlElement {
    document()
        .document_element()
        .expect("document root")
        .unchecked_into()
}
pub fn input(id: &str) -> HtmlInputElement {
    get(id).unchecked_into()
}
pub fn textarea(id: &str) -> HtmlTextAreaElement {
    get(id).unchecked_into()
}
pub fn select(id: &str) -> HtmlSelectElement {
    get(id).unchecked_into()
}
pub fn button(id: &str) -> HtmlButtonElement {
    get(id).unchecked_into()
}
pub fn element(tag: &str, class: &str, text: &str) -> HtmlElement {
    let e: HtmlElement = document()
        .create_element(tag)
        .expect("element")
        .unchecked_into();
    if !class.is_empty() {
        e.set_class_name(class);
    }
    e.set_text_content(Some(text));
    e
}
pub fn attr(e: &Element, name: &str, value: &str) {
    let _ = e.set_attribute(name, value);
}
pub fn append(parent: &Node, child: &Node) {
    let _ = parent.append_child(child);
}
pub fn clear(e: &Node) {
    e.set_text_content(None);
}
pub fn toggle(e: &Element, class: &str, active: bool) {
    let _ = e.class_list().toggle_with_force(class, active);
}
pub fn event(target: &EventTarget, name: &str, f: impl FnMut(Event) + 'static) {
    let cb = Closure::<dyn FnMut(Event)>::new(f);
    target
        .add_event_listener_with_callback(name, cb.as_ref().unchecked_ref())
        .expect("event registration");
    cb.forget(); // Page-lifetime static listeners; dynamic controls use delegation.
}
pub fn event_id(id: &str, name: &str, f: impl FnMut(Event) + 'static) {
    event(&get(id), name, f);
}
pub fn all(selector: &str) -> Vec<Element> {
    let nodes = document()
        .query_selector_all(selector)
        .expect("static selector");
    (0..nodes.length())
        .filter_map(|i| nodes.item(i)?.dyn_into().ok())
        .collect()
}
pub fn closest(event: &Event, selector: &str) -> Option<Element> {
    event
        .target()?
        .dyn_into::<Element>()
        .ok()?
        .closest(selector)
        .ok()
        .flatten()
}
pub fn storage_get(key: &str) -> Option<String> {
    window()
        .local_storage()
        .ok()
        .flatten()?
        .get_item(key)
        .ok()
        .flatten()
}
pub fn storage_set(key: &str, value: &str) {
    if let Ok(Some(s)) = window().local_storage() {
        let _ = s.set_item(key, value);
    }
}
pub fn storage_remove(key: &str) {
    if let Ok(Some(s)) = window().local_storage() {
        let _ = s.remove_item(key);
    }
}
pub fn theme(key: &str) {
    if let Some(t) = storage_get(key).filter(|s| matches!(s.as_str(), "dark" | "light")) {
        attr(&root(), "data-theme", &t);
    }
}
pub fn toggle_theme(key: &str) {
    let next = if root().get_attribute("data-theme").as_deref() == Some("dark") {
        "light"
    } else {
        "dark"
    };
    attr(&root(), "data-theme", next);
    storage_set(key, next);
}
pub fn text(id: &str, t: &str) {
    get(id).set_text_content(Some(t));
}
pub fn string(obj: &JsValue, key: &str) -> String {
    js_sys::Reflect::get(obj, &key.into())
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_default()
}
pub fn field(obj: &JsValue, key: &str, v: &JsValue) {
    let _ = js_sys::Reflect::set(obj, &key.into(), v);
}
pub fn number(obj: &JsValue, key: &str) -> Option<u32> {
    js_sys::Reflect::get(obj, &key.into())
        .ok()?
        .as_f64()
        .and_then(|n| (n >= 0.0 && n <= u32::MAX as f64 && n.fract() == 0.0).then_some(n as u32))
}
pub fn boolean(obj: &JsValue, key: &str) -> bool {
    js_sys::Reflect::get(obj, &key.into())
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}
pub fn params() -> UrlSearchParams {
    UrlSearchParams::new_with_str(&window().location().search().unwrap_or_default())
        .expect("query parameters")
}
pub fn copy(text: String, on_complete: impl FnOnce(bool) + 'static) {
    let navigator = window().navigator();
    let Some(clipboard) = js_sys::Reflect::get(&navigator, &"clipboard".into())
        .ok()
        .and_then(|v| v.dyn_into::<Clipboard>().ok())
    else {
        on_complete(false);
        return;
    };
    let promise = clipboard.write_text(&text);
    spawn_local(async move {
        on_complete(JsFuture::from(promise).await.is_ok());
    });
}
pub fn temporarily(e: Element, message: &str, original: String) {
    e.set_text_content(Some(message));
    let cb = Closure::once_into_js(move || e.set_text_content(Some(&original)));
    let _ =
        window().set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), 1400);
}
pub fn download(name: &str, text: &str) {
    let contents = js_sys::Array::new();
    contents.push(&text.into());
    let opts = BlobPropertyBag::new();
    opts.set_type("text/plain;charset=utf-8");
    if let Ok(blob) = Blob::new_with_str_sequence_and_options(&contents, &opts)
        && let Ok(url) = Url::create_object_url_with_blob(&blob)
    {
        let a: HtmlAnchorElement = element("a", "", "").unchecked_into();
        a.set_href(&url);
        a.set_download(name);
        if let Some(body) = document().body() {
            append(&body, &a);
            // Avoid recursively invoking the delegated page click handler.
            let stop = Closure::<dyn FnMut(Event)>::new(|event: Event| event.stop_propagation());
            let _ = a.add_event_listener_with_callback("click", stop.as_ref().unchecked_ref());
            a.click();
            let _ = a.remove_event_listener_with_callback("click", stop.as_ref().unchecked_ref());
            a.remove();
        }
        let _ = Url::revoke_object_url(&url);
    }
}
