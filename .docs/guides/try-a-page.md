# Trying a page by hand

The parts of a page and the shortcuts are held by vectors and by tests in
Node. Those cannot tell what Tab reaches in a browser, whether the focus is
seen, or what a screen reader says. A person can, with the page in
[`crates/lunarlight-dom/examples/`](../../crates/lunarlight-dom/examples).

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

And once with a keyboard alone, with no screen reader and no mouse.

## What to look for

| Part | Do | It is right when |
|---|---|---|
| Shortcuts | press `j`, `g` then `t`, and Control or Command with `s` | each does what the table says, and the table is read as words, not signs |
| Shortcuts | type a `j` in a field, and write with a Japanese or Chinese input method | the text is written and nothing else happens |
| Shortcuts | press Escape, then `j` | single letters are off, and it is said |
| The list | press Tab until the list, then Tab again | it is one stop, and the next Tab leaves it |
| The list | walk by the arrows, Page Down and End | the row is seen, and its place is said "of 5000" |
| The list | scroll the active row far away by the wheel, then press an arrow | the list comes back to the row after it |
| The list | delete the last row, and one in the middle | the neighbour has the focus, and the deletion is said once |
| The dialog | open it, press Tab around, press Escape | its question is said, Cancel has the focus first, and the button that opened it has it after |
| The dialog | press `j` while it is open | nothing moves behind it |
| Tabs | walk by the arrows, turn the page's direction, walk again | the arrow goes to the tab it points at |
| Tabs | open the second | its text is read by an Arabic voice, where one is installed |
| The name | type quickly, then wait | "Checking" is said once, then what came of it, and nothing at each key |
| The name | type a name with an `x`, then go back to the field | the error is read with the label, and before the help |
| The text | change it, then use the link, then close the tab | the page asks for the link, and the browser for the tab |

A phone may close the tab without a question: browsers do not promise one
there.

What fails is a fault of the part and is mended there, or, where one screen
reader alone does it, is written in [the spec](../spec/l2-page.md).
