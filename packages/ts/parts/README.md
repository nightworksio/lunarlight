# @nightworksio/lunarlight-parts

What the parts of a page do for a person who has no mouse, or does not see
them: a long list walked by keys, a dialog, tabs, a notice, a field, an
answer asked for while a person types, a text that is not saved, one that
is copied, and values a page keeps. It has no look, and names no browser
type and no framework.

It answers as the Rust crate `lunarlight-parts` does, and the shared vectors
in `vectors/parts` hold both to that.

```ts
import { List } from '@nightworksio/lunarlight-parts';

const rows = Array.from({ length: 5_000 }, (_, row) => `row-${row}`);
const list = new List('messages', 'listbox', rows, { guess: 20 });

// Only what is near the view is drawn, and the row Tab reaches.
list.draw({ top: 40_000, height: 600, beyond: 100 }); // { first: 1995, end: 2036, …, kept: 0 }

list.go('row-2000');
list.press('ArrowDown', 600); // { to: { key: 'row-2001', id: 'messages-row-2001', focus: true } }
list.row('row-2001'); // { id, role: 'option', 'aria-posinset': '2002', tabindex: '0', … }

// The row that has the focus is taken away, and its neighbour gets it.
const left = rows.filter((key) => key !== 'row-2001');
list.change(left, 40_000).moved?.key; // 'row-2002'

// The page is left and come back to, and the list is made anew.
const mark = list.mark({ top: 40_000, height: 600 });
const anew = new List('messages', 'listbox', left, { guess: 20 });
anew.resume(mark, 600).top; // 40000, with 'row-2002' the active one
```

- `List` keeps which row is active and how high each is by the row's key.
  Drawing, walking and measuring cost the same in a list of any length, up
  to `MOST_ROWS`.
- A step past an end answers `{ past: 'start' }` or `{ past: 'end' }`, so that
  the page can move the focus on. `stepFrom` goes on from a row that a filter
  took out, to the nearest that is in the list.
- Rows that hold links are a list of `links`: `row` has the role, and `link`
  the attributes of the link within, which stays one.
- With `several`, `press({ key, shift: event.shiftKey }, page)` chooses the
  rows that are walked over, `toggle` one, and `chosen` names them. Hand no
  part a key that is pressed with any other modifier.
- A `Mark` is a plain value that JSON writes, and `markOf` reads what was
  kept, or answers nothing where it is no mark. `resume` puts the row that
  was active where it stood before any is measured, or its neighbour where it
  is gone.
- `settle` answers where the focus goes after an action, by a `Plan`: the
  first of the places the caller names that is in the page.
- `dialogAttributes`, `Tabs`, `region` with `Notices`, and
  `fieldAttributes` name and tie together the elements of each.
- `written` is the `lang` and `dir` of one element's text.
- `Asking` waits until a person pauses, says which question to ask and which
  to drop, and passes over an answer that comes too late. It sends nothing.
- `Leaving` answers what becomes of a link, of back and of closing the tab
  while something is not saved.
- `copy(window, text, field)` puts a text on the clipboard. Where it cannot it
  selects the field for the person to copy by hand, and answers why:
  `missing`, `refused`, `gesture`, `unfocused` or `failed`. Call it in the
  listener of the press. A secret is handed over by its `expose`.
- `Shelf.of(prefix)` keeps an application's values in a browser's storage,
  each under its prefix and a name, `editor:draft`. A name that names a
  credential, as `api-token` does, is refused, and so is a value past
  `MOST_KEPT`. `keep`, `kept`, `forget` and `names` do it in the `Storage`
  that `storageOf(window, 'local')` answers, and never throw: a refusal is
  `{ unkept }`, such as `secret`, `long`, `full` or `refused`.

Attributes are an object. One that is `undefined` is an attribute the
element is to lose:

```ts
import type { Attributes } from '@nightworksio/lunarlight-parts';

function dress(element: Element, attributes: Attributes): void {
    for (const [name, value] of Object.entries(attributes)) {
        if (value === undefined) {
            element.removeAttribute(name);
        } else {
            element.setAttribute(name, value);
        }
    }
}
```

A height is a whole number of a unit the caller chooses, and one with a
fraction is rounded. Rules and sources are in
[the spec](../../../.docs/spec/l2-page.md).
