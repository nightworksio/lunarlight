# Trying a page by hand

What a browser does with the parts of a page CI asks of a browser: it opens
the page in
[`crates/lunarlight-dom/examples/`](../../crates/lunarlight-dom/examples) in
Chrome, and tries it by the keyboard alone:

- what Tab stops at, where the focus goes, and that it is seen;
- that the list is where it was after back and after a reload;
- that nothing acts during a composition, and that a `<select>` keeps the keys
  it is opened by;
- that content that comes late takes the focus only where nobody went on;
- the role, the name and the states each part has.

What is left is a person's: what a screen reader makes of that, and whether
the page is pleasant to use.

## Building it

`just page` builds the page into `target/page` and tries it in the Chrome on
the `PATH`. To open it yourself:

`wasm-bindgen` is the command of the version `Cargo.lock` names.

```bash
cargo build --release --target wasm32-unknown-unknown -p lunarlight-dom --example page
wasm-bindgen --target web --out-dir target/page/built --out-name page target/wasm32-unknown-unknown/release/examples/page.wasm
cp crates/lunarlight-dom/examples/page.html target/page/index.html
python3 -m http.server --bind 127.0.0.1 --directory target/page 8000
```

The tests of `page.sh` call two modules more beside it, which the page itself
does not load.

The page is then at `http://127.0.0.1:8000/`.

## With what

One screen reader says a thing that another does not, so a part is tried
with each pair:

- VoiceOver with Safari, on a Mac and on a phone.
- NVDA with Firefox and with Chrome, on Windows.
- TalkBack with Chrome, on an Android phone.

## What to listen for

| Part | Do | It is right when |
|---|---|---|
| Shortcuts | read the table | the keys are said as words, not signs |
| Shortcuts | press Escape outside a field | it is said that single letters are off |
| Shortcuts | write in the text with a Japanese or Chinese input method of your own | it writes as anywhere else |
| The filter | type in it | the number of messages is said, and does not talk over what is typed |
| The list | walk by the arrows, Page Down and End | each row is said with its place, "of 5000" |
| The list | delete one in the middle | the neighbour is said, and the deletion once |
| The list | leave by a link from a row far down, and go back | Tab comes to that row, which is where it was |
| The list | hold Shift and walk by the arrows | each row is said to be selected |
| The pages | walk by the arrows | each is said to be a link, with its place, "of 3" |
| The content that comes late | ask for it and wait | its heading is said as it comes |
| The dialog | open it, then press Escape | its question and its warning are said, then the button that has the focus |
| Tabs | walk by the arrows | each tab is said with its place and that it is selected |
| Tabs | open the second | its text is read by an Arabic voice, where one is installed |
| The name | type quickly, then wait | "Checking" is said once, then what came of it, and nothing at each key |
| The link | press Copy the link | it is said that the link is copied, once |
| The name | type a name with an `x`, then go back to the field | the error is said with the label, and before the help |

## Whether it is pleasant

- Nothing is said twice, and nothing that a person did not ask for.
- What is said is short enough to be heard out before the next key.
- A long list can be left at once, and come back to where it was.
- The outline of the focus is easy to find, and moves in the order the page
  is read.

A phone may close the tab without a question: browsers do not promise one
there.

What fails is a fault of the part and is mended there, or, where one screen
reader alone does it, is written in [the spec](../spec/l2-page.md).
