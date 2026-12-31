---
goal: Make a page usable
---

# A page in a browser

What an application that runs in a browser needs of its page, for a person
who has no mouse or does not see it. The engines name no browser and no
framework: values go in, values come out. One thin crate joins them to the
DOM.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`shortcuts`](#shortcuts) | an application's keyboard shortcuts as one list | yes | | yes |
| [`parts`](#parts) | what the parts of a page do, without a look | yes | | yes |
| [`dom`](#dom) | a browser's page, for both | yes | | |
| [`leptos`](#leptos) | the page, for as long as a part of a Leptos application lives | yes | | |

## `shortcuts`

<!-- from: crates/lunarlight-shortcuts/src/lib.rs -->

```rust
use lunarlight_shortcuts::{
    Answer, Keys, Modifier, Platform, Press, Scope, Shortcut, Shortcuts, Way,
};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Does {
    Save,
    GoHome,
}

let mut shortcuts = Shortcuts::new(
    Platform::Apple,
    1_000,
    vec![Scope::over("page"), Scope::alone("dialog")],
    vec![
        Shortcut::new(Does::Save, "Save", "page", Keys::read("Primary+s")?).takes_over(),
        Shortcut::new(Does::GoHome, "Go home", "page", Keys::read("g h")?)
            .character(Way::Setting),
    ],
)?;

let save = Press::new("s", "KeyS").holding(Modifier::Meta);
assert_eq!(shortcuts.press(&save, 0), Answer::Act(Does::Save));
assert_eq!(shortcuts.press(&Press::new("g", "KeyG"), 10), Answer::Begun);
assert_eq!(shortcuts.press(&Press::new("h", "KeyH"), 20), Answer::Act(Does::GoHome));
```

Every shortcut is in one list, with its keys, what it does and the scope it
holds in. Two that clash are refused as the list is made, and so are the
keys a browser, a system or a screen reader has for itself. While a text is
typed only a shortcut with a modifier holds, a `<select>` keeps its arrows, and
while an input method composes none holds.

`help` is the list for a page that shows it, written as each platform writes
its keys.

A list holds 1,000 shortcuts, of up to four strokes each. See the
[crate README](../../crates/lunarlight-shortcuts/README.md),
[the spec](../spec/l2-page.md) and
[`vectors/shortcuts`](../../vectors/shortcuts).

## `parts`

<!-- from: crates/lunarlight-parts/src/lib.rs -->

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

`List` keeps by a row's key which is active and how high each is, and draws
only what is near the view. Beside it are `Dialog`, `Tabs`, `Notices` and
`Field`, and `Writing` for the language and direction of a text. How a list
is come back to is in [a guide of its own](../guides/come-back-to-a-list.md).

A step past an end is said, so that the page can move the focus on. In a list
of `Role::Links` the row has the role and the link within it stays a link. In
one of `several`, Shift chooses the rows it walks over.

A `Plan` says where the focus goes after an action: the first of the places
the caller names that is there.

<!-- from: packages/ts/parts/test/parts.test.ts -->

```ts
const plan = { wanted: ['opener', 'toolbar'], last: 'main' };
const to = (...there: readonly string[]): unknown => settle(plan, (one) => there.includes(one));
expect(to('main', 'toolbar', 'opener')).toBe('opener');
expect(to('main', 'toolbar')).toBe('toolbar');
expect([to('main'), to()]).toEqual(['main', undefined]);
```

`Asking` waits until a person who types pauses, says which question to ask
and which to drop, and keeps the last good answer meanwhile. `Leaving` is one
guard over a link, back and the closing of the tab while a text is not saved.

`Copying` says why a text is not on the clipboard, and `ByHand` how an element
is selected for the person to copy it. In TypeScript `copy` asks the page it is
handed:

<!-- from: packages/ts/parts/test/copy.test.ts -->

```ts
const { page: to, done } = page({ write: written });
const field = element(done, 'INPUT', 'a link');
expect(await copy(to, 'a link', field)).toEqual({ copied: true });
```

A `Shelf` keeps an application's values in a browser's storage, each under
its prefix and a name, and refuses a name that names a credential:

<!-- from: packages/ts/parts/test/keep.test.ts -->

```ts
expect(keep(held, editor, 'api-token', 'x')).toEqual({ unkept: 'secret' });
expect(kept(held, editor, 'password')).toEqual({ unkept: 'secret' });
```

A list holds 1,048,576 rows, and is refused where two have one key. It has no
look: a page is styled by the attributes the parts name. See the
[crate README](../../crates/lunarlight-parts/README.md),
[the spec](../spec/l2-page.md) and [`vectors/parts`](../../vectors/parts).

## `dom`

`listen` answers the presses that reach a window, `dress` gives an element
its attributes, `settle` puts the focus where a plan says, and `open` and
`closed` are for a `<dialog>`.

`Waited` tells whether the focus is still where it was once content has come
that it was to go to. `copy` puts a text on the clipboard, or selects a field
and says why not.

`storage`, `keep`, `kept`, `forget` and `names` hold a `Shelf`'s values in
the browser's storage. `moment_in` and `language_in` write a moment and a
language's name in the reader's words, by the browser's own `Intl`.

`mark_value` and `mark_of` are where a person was in a list, as an object the
browser keeps. A `Listener` and a `Timer` end with the value that holds them.
It is for `wasm32-unknown-unknown` and names no framework.

What only a browser and a screen reader show is tried by hand, on
[a page made for it](../guides/try-a-page.md). See the
[crate README](../../crates/lunarlight-dom/README.md).

## `leptos`

`use_shortcuts`, `use_scope`, `use_asking` and `use_unsaved` hold a listener,
an open scope, a wait and a guard until the part of the page that asked is
taken away. A shortcut the page has nothing to do for is `Declined`, and the
browser has its key.

The engines are values in the application's own signals. It is written over
Leptos' signals, `reactive_graph` 0.2, which Leptos 0.8 is built on. See the [crate README](../../crates/lunarlight-leptos/README.md).
