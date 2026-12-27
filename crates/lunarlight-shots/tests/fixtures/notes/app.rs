//! What the page does: it says that it started, and answers a key.

use wasm_bindgen::prelude::*;

#[wasm_bindgen(inline_js = "
export function show(text) {
    document.getElementById('state').textContent = text;
}
export function hear(answer) {
    addEventListener('keydown', (event) => show(answer(event.key)));
}
")]
extern "C" {
    fn show(text: &str);
    fn hear(answer: &Closure<dyn Fn(String) -> String>);
}

/// Starts the page, whose listener lasts as long as it does.
pub fn start() {
    let answer = Closure::<dyn Fn(String) -> String>::new(|key| format!("answered {key}"));
    hear(&answer);
    answer.forget();
    show("started");
}
