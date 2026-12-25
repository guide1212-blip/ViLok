#![cfg(target_arch = "wasm32")]

mod dom;
mod ingress;
mod playground;
mod site;
mod worker;

use wasm_bindgen::{JsCast, prelude::*};

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    match js_sys::global().dyn_into::<web_sys::DedicatedWorkerGlobalScope>() {
        Ok(g) => worker::start(g),
        Err(_) => {
            let document = dom::document();
            if document.get_element_by_id("workspace").is_some() {
                playground::start();
            } else {
                site::start();
            }
            Ok(())
        }
    }
}
