# lunarlight-parts

Layer 2, engines: what the parts of a page do for a person who has no
mouse, or does not see them. It has no look.

A list, a dialog, tabs and a field are written anew in each application,
and each time the same is forgotten: the focus that falls to the top of
the page with the row that had it, the arrow that goes the wrong way in
Arabic, the error that is seen beside a field and never read. The rules
are the ARIA Authoring Practices Guide's and WCAG 2.2's, and are here
once:

- `List`: rows walked by keys with one tab stop, a few or a hundred
  thousand, of which only those near the view are drawn. A `Mark` of it
  is where a person was, for a list made anew when they come back. A step
  past an end is said, rows that hold links keep them links, and Shift
  chooses the rows it walks over.
- `Plan`: where the focus goes after an action, and where when that
  place is gone.
- `Dialog`, `Tabs`, `Notices` and `Field`.
- `Writing`: the language and the direction of one element's text.
- `Asking`: an answer asked for while a person types.
- `Leaving`: one guard over every way out of a page that is not saved.
- `Copying`: why a text is not on the clipboard, and `ByHand`, how it is
  selected instead.
- `Shelf`: the values a page keeps in a browser's storage, each within
  its bounds, and never one whose name names a credential.

```rust
use lunarlight_parts::{Key, List, Role, View, Walked};

let rows = (0..5_000).map(|row| format!("row-{row}")).collect();
let mut list = List::new("messages", Role::Listbox, rows, 20)?;

// Only what is near the view is drawn.
let view = View { top: 40_000, height: 600, beyond: 100 };
let drawn = list.draw(&view);
assert_eq!((drawn.first, drawn.end), (1_995, 2_036));

// A key answers where the focus goes.
list.go("row-2000");
let walked = list.press(Key::Down, view.height);
let moved = walked.and_then(Walked::moved);
assert_eq!(moved.map(|to| to.id), Some("messages-row-2001".to_owned()));

// The row that has the focus is taken away, and its neighbour gets it.
let mut left = list.keys().to_vec();
left.retain(|key| key != "row-2001");
let changed = list.change(left, view.top)?;
assert_eq!(changed.moved.map(|to| to.key), Some("row-2002".to_owned()));

// The page is left and come back to, and the list is made anew.
let mark = list.mark(&view);
let mut anew = List::new("messages", Role::Listbox, list.keys().to_vec(), 20)?;
let back = anew.resume(&mark, view.height);
assert_eq!((back.top, anew.active()), (view.top, Some("row-2002")));
```

## Values in, values out

The engine names no browser and no framework, and reads no clock. It is
handed a `Key`, a scroll place, a height or a moment, and answers which
row is active, what has the focus and which `Attribute`s an element is
to have. An attribute with no value is one the element is to lose, so
whoever puts them on remembers nothing.

## The browser's own element first

Where HTML has an element that does the job, it is used and not written
again: `<dialog>` with `showModal`, which makes the rest of the page
`inert`, `<label>`, `<button>` for a tab, and `required`. What is here is
what they leave: names, places of the focus, and the parts HTML has none
for.

## How it is styled

By what it says, which is there for everyone: `[aria-selected="true"]`,
`[role="tab"]`, `[aria-invalid="true"]`, `:focus-visible`, `[hidden]`,
`dialog::backdrop`. It adds no class. What a style may not do is take the
outline of the focus away, or show by colour alone what an attribute says.

The answers are in `vectors/parts/`, for every implementation that reads
them.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
