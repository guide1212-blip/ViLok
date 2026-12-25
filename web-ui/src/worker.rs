use crate::dom::{field, number, string};
use crate::ingress;
use vilok::{budget::Budgets, engine, web::play};
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{DedicatedWorkerGlobalScope, MessageEvent};

pub fn start(scope: DedicatedWorkerGlobalScope) -> Result<(), JsValue> {
    let target = scope.clone();
    let f = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        let data = event.data();
        let Some(id) = number(&data, "id") else {
            return;
        };
        let action = string(&data, "action");
        let (ok, output, message) = match ingress::source(&ingress::get_text(&data, "source")) {
            Err(message) => (false, String::new(), message.into()),
            Ok(source) => match action.as_str() {
                "check" => match engine::check_with_budgets(&source, &Budgets::default()) {
                    Ok(_) => (true, String::new(), "Check passed. No steps ran.".into()),
                    Err(msg) => (false, String::new(), msg),
                },
                "run" => match ingress::answers(&ingress::get_text(&data, "input")) {
                    Err(message) => (false, String::new(), message.into()),
                    Ok(input) => {
                        let result = play::run(&source, &input, play::PLAYGROUND_OUTPUT_LIMIT);
                        (
                            result.ok,
                            String::from_utf8_lossy(&result.output).into_owned(),
                            result.message,
                        )
                    }
                },
                _ => (false, String::new(), "Unknown worker action.".into()),
            },
        };
        let reply = js_sys::Object::new();
        field(&reply, "id", &id.into());
        field(&reply, "action", &action.into());
        field(&reply, "ok", &ok.into());
        field(&reply, "output", &output.into());
        field(&reply, "message", &message.into());
        let _ = target.post_message(&reply);
    });
    scope.add_event_listener_with_callback("message", f.as_ref().unchecked_ref())?;
    f.forget();
    let ready = js_sys::Object::new();
    field(&ready, "action", &"init".into());
    field(&ready, "ok", &true.into());
    scope.post_message(&ready)
}
