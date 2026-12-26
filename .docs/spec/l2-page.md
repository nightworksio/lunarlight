# Lunarlight — specification, L2 engines of a page

Part of [SPEC.md](../../SPEC.md), which says how the layers fit together
(2.2) and how to cite a section. These are the engines an application that
runs in a browser is made with: its keyboard shortcuts.

Each names no browser type and no framework. A key, a focus or a scroll
place is a value it is handed, and what to do is a value it answers, so it
is tested as a function and held by vectors.

## L2 `lunarlight-shortcuts` (+ `lunarlight-dom`)

- An application lists its shortcuts in one place, each a typed value: its
  `Keys`, what it does in the application's own type, its label and its
  `Scope`. Nothing is found by an attribute or registered from afar.
- `Shortcuts::new` refuses a list that cannot work, by the first shortcut at
  fault: one of a scope that is not listed, one that does what another does,
  keys that are another's of the scope or the start of them, and keys that
  are kept. It is held to this on Apple's keyboards and on every other, so a
  clash of `Primary+k` and `Control+k` is found on either.

### Keys

- A key is known by what it writes (`Key::Written`, the value of
  `KeyboardEvent.key`) or by where it is (`Key::Placed`, that of
  `KeyboardEvent.code`), both as UI Events names them. The first is for a
  key that stands for a word and is found by what is printed on it; the
  second for keys chosen by where the fingers are.
- A keyboard that writes another script writes no Latin letter, so a
  shortcut that is to hold there has a second set of keys, by place
  (`Shortcut::or`). Nothing falls back to a place by itself.
- `Modifier::Primary` is Command on an Apple keyboard and Control on any
  other. The modifiers held are the stroke's, no more and no fewer.
- A symbol is the exception: a keyboard may need Shift, `AltGr` or Option to
  write `?` or `@`, so those are passed over, and Shift beside a symbol is
  refused as saying nothing. A capital letter is `Shift` and the letter.
- A key known by its place is not pressed while `AltGr` is down, which
  Windows tells of as Control and Alt: a person writes a character there.
  Option on an Apple keyboard is a modifier like another, though Firefox
  says `AltGraph` of it.
- A place on the number pad, or one the keyboard of the United States has
  not, counts as the digit or sign it writes, in a clash and as a character.
- A sequence has at most four strokes, and the next is waited for the
  milliseconds the application says. A press that does not go on with it
  ends it and counts as a press of its own; a modifier pressed alone, and a
  key that is still down, do neither.

### Scopes and typing

- The first scope is always open, and `open` and `close` say which others
  are. The last opened covers the others: the same keys are its own, and one
  that stands alone, as a modal dialog does, lets nothing below it hold.
- Where a text is typed, a shortcut holds if its first stroke carries a
  modifier that keeps it from writing a character, and is silent if not.
  Option writes one on an Apple keyboard, so it does not count there.
  `Typing` says otherwise for one shortcut: `Always` or `Never`.
- `takes_text` says which elements those are: a text `<input>`, a
  `<textarea>`, a `<select>`, whose letters choose, and what is
  `contenteditable`.
- Nothing acts while an input method composes: neither where `isComposing`
  is true nor where the key's code is 229, which a browser may send alone
  for the press that begins or ends a composition.
- A key held down acts once, unless the shortcut `repeats`. The browser is
  kept from it all the same, or its own command would follow the page's.

### What is refused, and what has to be said

`keeper` says who uses a stroke already, on each platform:

| Keeper | Strokes | A shortcut of one |
|---|---|---|
| system | Tab; Space or Escape with a modifier but Shift; the Windows key; Alt with a function key; `Primary` with N, Q, T or W | is refused |
| assistive | Insert; Control with Option on an Apple keyboard | is refused |
| browser | a character with any modifier but Shift; the arrows, Home, End, Page Up and Down, Enter, Space and Backspace; F1 to F12; `/` and `'` | is refused until it says `takes_over` |

- The first two are what the ARIA Authoring Practices Guide says to keep
  clear of (Developing a Keyboard Interface, Keyboard Shortcuts), with the
  strokes a browser never hands to a page. Tab is how a person without a
  mouse moves on, and a page that takes it is a trap (WCAG 2.2, 2.1.2).
- A shortcut of characters alone, Shift and Space counted among them, and a
  sequence of such, is refused until it says how it meets WCAG 2.2, 2.1.4
  (Character Key Shortcuts). `Way::Setting`: the application offers
  to turn it off or give it other keys. `Way::Focus`: its scope is open only
  while its part of the page has the focus, which the lowest scope never is.
- `turn`, `remap` and `restore` are that setting. Keys a person chose are
  held to the same rules, but that a browser's are theirs to take. A refusal
  leaves the keys as they were, and `Keys` are written and read as a text,
  so an application keeps them.

### The help

- `help` answers the whole list in its order, each with its label, its
  scope, whether it is on, and its keys `written` three ways: as the
  platform shows them (`⇧⌘K`, `Ctrl+Shift+K`), as they are said (`Shift
  Command K`, `Question Mark`, `G then I`), and as `aria-keyshortcuts`
  writes them.
- The words are the application's, handed in by name, so that they are in
  the page's language; `english` has the English ones.
- `aria-keyshortcuts` names the keys that are pressed (WAI-ARIA 1.2). A
  sequence cannot be written in it, and neither can a symbol such as `?`,
  whose keys differ from one keyboard to the next: both answer none.
- A key known by its place is shown as the keyboard of the United States
  has it. Only Chromium's `Keyboard.getLayoutMap` tells another's.

### The page

- `dom` is the adapter over a browser's DOM, and names no framework. `press`
  reads a `KeyboardEvent` as the engine's `Press`, `platform` the
  navigator's, and `listen` asks for the answer to each press on a target,
  calls `preventDefault` where it was taken and says what is to be done.
  Its `Listener` listens until it is dropped.
- A text is typed where the innermost element of the event's path takes one,
  so a field inside an open shadow root counts. In a closed one the page
  sees the host alone, and a component that has one stops the event itself.
- An event another listener kept from the browser already is that
  listener's: a part that uses a key of its own wins over the page.
- A `keydown` with no `key`, which a browser sends to a field it fills in
  for the person, is no press and is passed over.

The lists of keys and words are in `tables.json`, which the twins' tests
read. Vectors under `vectors/shortcuts/`.
