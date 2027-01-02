# Lunarlight — specification, L2 engines of a page

Part of [SPEC.md](../../SPEC.md), which says how the layers fit together
(2.2) and how to cite a section. These are the engines an application that
runs in a browser is made with: its keyboard shortcuts, and what the parts
of its page do for a person who has no mouse or does not see them.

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
- Two parts of a page may hold one scope, and neither has to know of the
  other: each opens it once and closes it once, and it is open until the last
  of them lets go. A part inside a dialog that opens a scope of the page
  behind has it over the dialog, and leaves it below again as it closes.
- `open` and `close` answer whether that changed what covers what. Where it
  did not, a sequence that was begun goes on.
- Where a text is typed, a shortcut holds if its first stroke carries a
  modifier that keeps it from writing a character, and is silent if not.
  Option writes one on an Apple keyboard with a letter, a digit or
  Enter, so it does not count with those. `Typing` says otherwise for one
  shortcut: `Always` or `Never`.
- `Input::of` says which elements those are: `Text`, for a text `<input>`, a
  `<textarea>` and what is `contenteditable`, or `Select`.
- A `<select>` is opened by Alt with the arrow down and gone through by the
  arrows, Home, End and Page Up and Down. With any modifier those are its own,
  and only a shortcut that is `Always` takes them.
- Nothing acts while an input method composes: neither where `isComposing`
  is true nor where the key's code is 229, which a browser may send alone
  for the press that begins or ends a composition.
- A key held down acts once, unless the shortcut `repeats`. The browser is
  kept from it all the same, or its own command would follow the page's.
- An application that has nothing to do for a shortcut at a moment leaves the
  key to the browser and says so by `decline`. The browser then has it for as
  long as it is held down.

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

## L2 `lunarlight-parts` (Rust + TS)

- The behaviour of a page's parts, without a look. Each is a value that is
  handed a key, a height, a scroll place or a moment, and answers what is
  active, what has the focus and the `Attribute`s of its elements. One with
  no value is an attribute the element is to lose, so an adapter sets what
  it is told and remembers nothing.
- The rules are those of the ARIA Authoring Practices Guide (APG) and of
  WCAG 2.2, cited below by their names and numbers. The browser's own
  element comes first: `<dialog>`, `inert`, `<label>`, `<button>`,
  `required`. What HTML has none for is here.
- A page is styled by what the attributes say, `[aria-selected="true"]` or
  `[hidden]`, and by `:focus-visible` and `::backdrop`. No class is added.

### A list

- A `List` has rows known by keys of their own, never by their numbers. Which
  is active, which is chosen and how high each is hold by the key, however
  the rows are filtered, ordered, added to or taken away.
- Tab reaches one row, and the arrows go on from it (APG, Developing a
  Keyboard Interface). `Focus::Roving` has the focus on the row, by a
  `tabindex` that moves: the browser then scrolls to it, and every screen
  reader follows. `Focus::Pointed` leaves the focus in another element,
  which names the row by `aria-activedescendant`: for a list beside a field
  that is typed in all the while.
- The keys are those of APG's listbox: the arrows of its line, Home, End,
  and Page Up and Down by what is seen. Finding a row
  by typing its first letters, which APG recommends, is not in it: over
  thousands of rows that is a filter's work.
- A step answers the row it goes to, or `Past` the end it leads past, where
  nothing is active that was not. The page may move the focus on from there. A
  list with no rows is past its end at once.
- `step_from` takes a step from a row that a filter took out, as one that was
  open and no longer fits once it is saved. It goes to the nearest row on its
  way that is in the list, by the order of all of them.
- A list of `Role::Links` is walked by the link or the button each row holds.
  The row is a `listitem` with its place, and `link` answers what the element
  within is reached by, with no role, so that it is said to be a link. An
  `option` and a `menuitem` hide what is in them, so neither holds one.
- One row is chosen by `choose`, and with `several` any number:
  `aria-multiselectable` says so. `toggle` is the space bar's. Shift with a key
  of the list chooses from the row it began at to the one come to, as APG's
  listbox has it, and a step back lets go again. A row that is filtered out
  stays chosen, and `chosen` leaves it out.
- `draw` answers the rows near the view, at most 500, and the room to leave
  before and after them. Those in view come first, however far beyond it
  more are asked for. The row Tab reaches is drawn wherever it is, since a
  row that has the focus and leaves the page drops it to the top, and so is
  the row that is pointed at, which `aria-activedescendant` has to find.
- `aria-posinset` and `aria-setsize` are on every row, as WAI-ARIA 1.2 asks
  where only a part of a set is in the page.
- Heights differ and are measured as rows are drawn; a row not measured is
  taken to be as high as was guessed. They are kept with the sums of every
  two, and of every two of those, twenty levels in every list, so drawing,
  walking and measuring pass twenty numbers whatever the length. A list has
  at most 1,048,576 rows.
- `new`, `change` and `chosen` pass over every row. Rows that were walked with
  Shift are held by their places until the rows change or `toggle` is called,
  so the step after a walk over all of them takes as long as any other.
- `change` gives a list other rows. What was seen stays where it was, and an
  active row that is gone hands it to the next after it that stays, or else
  to the nearest before it, or else to the first there is. `emptied` says
  that there is none.
- `mark` is where a person is in a list, for one that is made anew: the
  active row and its place, and the rows in view with their heights. Those
  are some twenty rows, whatever the length of the list.
- `resume` is given a mark before a row is measured. The active row stands
  where it stood, and Tab reaches it. The heights make that so near the end
  too, where rows as low as was guessed would leave no room below it. Where
  the active row was out of view, what was in view stays there.
- A row that is gone by then, or filtered out, hands its place to the next
  that was in view, or else to the nearest before it. Where none of those is
  left, it goes to the row at its place in the list, or to the last.

### The focus after an action

- The caller says where the focus goes. In a list it takes `Step::Next` once
  a row is saved; elsewhere a `Plan` names elements in order of preference,
  and one that is always there.
- `settle` answers the first that is in the page. So a place that is gone by
  then is passed over for the next, and the focus does not fall to the top
  of the page (WCAG 2.2, 2.4.3). Where not even the last is there it answers
  nothing, and the caller is to say so, as that is a fault of the page.

### A dialog

- It is a `<dialog>` opened by `showModal`, which makes the rest of the page
  inert, closes by Escape, and gives the focus back as it closes. Tab goes on
  to the browser's own controls from its end and not round, which HTML
  leaves to the browser and WCAG allows.
- `Dialog` adds what the browser cannot know (APG, Dialog): its name, from a
  title or a text; the element that explains it; `alertdialog` for one that
  cannot wait; where the focus starts, for one whose first button deletes;
  and by a `Plan` where it goes when what opened the dialog is gone.

### Tabs, a notice and a field

- `Tabs` go round by the arrows of their line, and Home and End (APG, Tabs).
  `Activation::Automatic` shows a panel as the focus comes to its tab, and
  `Manual` once Enter or Space is pressed, for one that takes time to come.
  A panel whose first content cannot have the focus is a stop of Tab itself.
- `Notices` writes into a region that is in the page and empty from the
  start (WCAG 2.2, 4.1.3): `status`, or `alert` for what cannot wait. The
  same notice twice has a space more the second time, or nothing would
  change and nothing be read.
- `Field` ties a label, a help and an error to a field: `for`, and
  `aria-describedby` with the error first, and `aria-invalid` (WCAG 2.2,
  1.3.1, 3.3.1, 3.3.2). `aria-errormessage` is not used, as not every
  screen reader says it.

### The language and direction of a text

- `Writing` answers the `lang` and `dir` of one element, for a page that
  holds a translation beside its source (WCAG 2.2, 3.1.2). Where nobody said
  what a text is, `lang` is empty, which says so, and `dir` is `auto`.
- In a line of rows or tabs the arrows follow the direction the part is
  shown in: from right to left, the arrow to the left goes to the next. A
  row's own direction does not change that.

### An answer asked for while a person types

- `Asking` is states and times, with the clock and the question handed in:
  it sends nothing and names no client. `typed` waits until the person
  pauses, `tick` answers the question to ask, by a number, once it is due,
  and `answered` and `failed` tell it what came.
- A text that changes drops the question that is out. Its answer is passed
  over whenever it comes, so an older one never shows over a newer.
- `State` keeps `checking`, `checked` and `failed`, which is that nobody
  knows, apart. The last good answer and the text it is about are there
  throughout.
- `says` is the state to read aloud: once as it is being checked, however
  often the question is asked anew, and once for what came of it.

### Leaving a text that is not saved

One `Leaving` holds what is not saved, by part, and is asked before each way
out. What a browser lets a page do differs:

| Way | What the page may do | The answer |
|---|---|---|
| a link in the application | ask in its own words before it goes | `Stay { back: false, ask }` |
| back and forward | go to where it was, since `popstate` tells it afterwards, and then ask | `Stay { back: true, ask }` |
| closing the tab, or another site | have the browser ask (`beforeunload`) | `Browser` |

- As a tab closes, the browser shows words of its own, and only where the
  person did something on the page first. On a phone the event is not sure to
  come. A text that must not be lost is kept as a draft when the page is
  hidden (`visibilitychange`), and the question is a courtesy over that.
- A page listens for `beforeunload` only while something is unsaved, since a
  browser may keep a page that listens out of its back-forward cache.
- A question stays asked until it is `answered`, though all is saved while the
  dialog is open: whoever answers it goes the way they were going. To leave
  without being asked ends it.

### Copying a text

- `Copying` is what a page was as it asked for a text to be copied, and
  `uncopied` why it was not. A browser throws `NotAllowedError` whatever the
  reason, so the reason is the likeliest by what the page was:

| Reason | When |
|---|---|
| `missing` | there is no `navigator.clipboard`, as on a page that is neither `https` nor from the same machine |
| `unfocused` | it was refused, and the page did not have the focus |
| `gesture` | it was refused, and the browser says nobody had just pressed anything |
| `refused` | it was refused otherwise: a person's setting or a permissions policy |
| `failed` | anything else was thrown |

- `ByHand` says how an element is selected instead: a field by its own
  `select`, the text of any other element as the page's is. A password's
  field is not, since a browser copies nothing out of it.
- `dom`'s `copy`, and the TypeScript package's over a page it is handed, ask
  the browser as they are called, inside the press. Where the text is not on
  the clipboard they select the field and answer whether that worked.
- The text is a borrowed `&str` or a `string`, so a secret is handed over by
  its `expose` alone. No answer and no error holds any of it.
- `document.execCommand('copy')` is not used, by any name. It is deprecated,
  it needs the person's selection for itself, and its `true` is no promise
  that anything was copied. Where it would still help, on a page with no
  clipboard, the selected field and the person's own keys do the same.

### Keeping a value

- A `Shelf` is one application's values in a browser's storage, each kept
  under its prefix and a name, `editor:draft`, so another part of the
  origin neither reads nor clears them. `Area` is `local` or `session`.
- A prefix and a name are ASCII letters, digits, `-`, `_`, `.` and `/`, at
  most 64 and 128 characters. A value is at most 1,048,576 UTF-16 code
  units, a fifth of what a browser holds for an origin.
- Nothing that names a credential is kept. A prefix or a name is refused
  where one of its words, whole, names one, as `secret`'s `names_a_key`
  reads a path's segment: `api-token` and `keys` are, `keyboard` is not.
  Storage is read by every script of the origin, so a token belongs in a
  cookie the page cannot read.
- `name_of` reads a key back into its name, and answers none for another
  shelf's or for a name it would refuse, as one an older page wrote.
- `Unkept` says why a value is not kept or read:

| Reason | When |
|---|---|
| `prefix`, `name` | written otherwise than above |
| `secret` | it names a credential |
| `long` | the value is past its bound |
| `missing` | the page has no such storage |
| `full` | the browser threw `QuotaExceededError`, or an older Firefox its own name for it |
| `refused` | the browser threw `SecurityError`: a person's setting, or a frame of another site |
| `failed` | anything else was thrown |

- `dom`'s `storage`, `keep`, `kept`, `forget` and `names`, and the
  TypeScript package's over a `Storage` it is handed, do it in a page.

### The page

- `dom`, the adapter `shortcuts` has too, does what is answered. `dress`
  sets and removes attributes; `pressed` reads a key pressed alone or with
  Shift, and outside a composition; `direction` is the one the element's
  style ends up with; `view`, `height` and `scroll` are in whole pixels.
- `settle` asks each place of a plan to take the focus and goes on to the
  next where it did not: one that is there and is hidden or disabled takes
  none. `open` and `closed` do the same for a `<dialog>`.
- `Waited` is where the focus was as content was asked for that takes time.
  Once that has come the page moves the focus to it where it stayed since, or
  is nowhere. A person who went on, as into a field, is not pulled out of it.
- `settle_drawn` does that once what was just drawn is there: at the
  browser's next frame, after a framework that draws in a promise or at a
  frame it asked for first. `Drawn` is that frame, which dropping it cancels.
- `ask_before_closing` has the browser ask while its listener is held, and
  `stay` puts the page's address back after the browser went from it.
  `push` puts an address in the address bar as a place to go back to, and
  `replace` one in place of the one there, which going back passes by.
- `moment_in` and `language_in` ask the browser's own `Intl`, which carries
  CLDR for every language it is set to, so a page carries no second copy.
  `languages` is the person's, in their order. A language the browser does
  not read is passed over, since one would have it refuse them all.
- A moment is written in the person's own time zone, by `Length`, the
  `dateStyle` and `timeStyle` of `Intl`. A language is named with no
  fallback: where the browser knows no name, the answer is none and never
  the tag.
- A row not measured is as high as was guessed, so measuring those above the
  view moves what is seen. The caller scrolls by as much as `top` of the
  first row in view changed, as the example page does.
- `mark_value` and `mark_of` write a mark as a plain object and read it
  again, the same one the TypeScript package answers. What is no mark is
  read as none, since a browser may keep what an older page wrote.
- A row that has the focus is the active one: the caller hands `go` the row
  a `focusin` came to, or the first arrow after Tab would stay on it.
- Its tests run in Node, over events that are a browser's and elements that
  are not. What is the browser's to do is asked of a browser: `page.sh` opens
  the page of `crates/lunarlight-dom/examples/` in the Chrome of CI's runner
  and tries it by the keyboard alone, and reads the tree a screen reader is
  handed.
- What a screen reader makes of that tree, and whether the page is pleasant
  to use, a person tells: [the guide](../guides/try-a-page.md) says how.

### In Leptos

- `leptos` joins the page to an application of Leptos. The engines stay
  values in signals the application has, so it joins only how long a thing
  lives: `use_shortcuts` a listener, `use_scope` an open scope, `use_asking`
  the wait for a pause, and `use_unsaved` the question of a closing tab. Two
  parts that hold one scope need no word between them.
- What `use_shortcuts` acts by answers nothing where it acted, or `Declined`,
  and the browser has the key.
- It is over `reactive_graph` 0.2.16, the signals and owners that Leptos 0.8
  re-exports, and not over `leptos`, which brings second versions of crates
  that `deny.toml` holds to one.

The bounds and names are in `tables.json`, which the twins' tests read.
Vectors under `vectors/parts/`.
