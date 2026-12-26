# Trying a page by hand

The parts of a page and the shortcuts are held by vectors and by tests in
Node. What a page looks and sounds like, only a person can tell, with the
page in [`crates/lunarlight-dom/examples/`](../../crates/lunarlight-dom/examples).
What a browser could check by itself is listed in
[P10.91](../todo/moth-next.md).

## Building it

`wasm-bindgen` is the command of the version `Cargo.lock` names.

```bash
cargo build --release --target wasm32-unknown-unknown -p lunarlight-dom --example page
wasm-bindgen --target web --out-dir target/page/built --out-name page target/wasm32-unknown-unknown/release/examples/page.wasm
cp crates/lunarlight-dom/examples/page.html target/page/index.html
python3 -m http.server --bind 127.0.0.1 --directory target/page 8000
```

The page is then at `http://127.0.0.1:8000/`.

## With what

One screen reader says a thing that another does not, so a part is tried
with each pair:

- VoiceOver with Safari, on a Mac and on a phone.
- NVDA with Firefox and with Chrome, on Windows.
- TalkBack with Chrome, on an Android phone.

And once with the keyboard alone and no screen reader, to see where the
focus is.

## What to hear and to see

| Part | Do | It is right when |
|---|---|---|
| Every part | press Tab through the page | the focus is always seen, and moves in the order the page is read |
| Shortcuts | read the table | the keys are said as words, not signs |
| Shortcuts | write in the text with a Japanese or Chinese input method | the text is written as anywhere else, and nothing else happens |
| Shortcuts | press Escape outside a field | it is said that single letters are off |
| The list | walk by the arrows, Page Down and End | the row is seen whole, and its place is said "of 5000" |
| The list | delete one in the middle | the neighbour is said, and the deletion once |
| The dialog | open it, then press Escape | its question and its warning are said, then the button that has the focus |
| Tabs | walk by the arrows | each tab is said with its place and that it is selected |
| Tabs | open the second | its text is read by an Arabic voice, where one is installed |
| The name | type quickly, then wait | "Checking" is said once, then what came of it, and nothing at each key |
| The name | type a name with an `x`, then go back to the field | the error is said with the label, and before the help |
| The text | change it, then close the tab | the browser asks, in words of its own |

A phone may close the tab without a question: browsers do not promise one
there.

What fails is a fault of the part and is mended there, or, where one screen
reader alone does it, is written in [the spec](../spec/l2-page.md).
