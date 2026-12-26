# lunarlight-dom

Layer 2, engines, runtime adapter: a browser's page, for the engine of
shortcuts.

`lunarlight-shortcuts` reads a press as a value and answers what it comes
to. This crate reads the value from a `KeyboardEvent`, and keeps the key
from the browser where the answer took it. It decides nothing itself and
names no framework, so an application that uses one, or none, puts the
same calls where it likes.

- `platform` says which keyboard the person is at.
- `press` reads one event, with whether a text is typed where it was
  pressed, inside a shadow root too.
- `listen` asks for the answer to each press on a target, and says what
  is to be done. The `Listener` it answers listens until it is dropped.

```rust
let window = web_sys::window().ok_or("no window")?;
let on = lunarlight_dom::platform(&window.navigator());
let shortcuts = Rc::new(RefCell::new(Shortcuts::new(on, 1_000, scopes, listed)?));
let answering = Rc::clone(&shortcuts);
let listener = lunarlight_dom::listen(
    &window,
    move |press, now_ms| answering.borrow_mut().press(press, now_ms),
    move |does| app.handle(does),
)?;
```

An event another listener has kept from the browser already is that
listener's, and is passed over: a part of the page that uses a key of
its own wins over the page's shortcuts.

It exists on `wasm32-unknown-unknown`, beside the page: anywhere else
this crate is empty.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
