# @nightworksio/lunarlight-shortcuts

An application's keyboard shortcuts, listed in one place and asked what
each press of a key comes to. It answers as the Rust crate
`lunarlight-shortcuts` does, and the shared vectors in `vectors/shortcuts`
hold both to that. It names no browser type and no framework.

```ts
import { Keys, Shortcuts, english } from '@nightworksio/lunarlight-shortcuts';

const shortcuts = new Shortcuts(
    'apple',
    1_000,
    [
        { name: 'page', alone: false },
        { name: 'dialog', alone: true },
    ],
    [
        {
            does: 'save',
            label: 'Save',
            scope: 'page',
            keys: [Keys.read('Primary+s')],
            takesOver: true,
        },
        {
            does: 'home',
            label: 'Go home',
            scope: 'page',
            keys: [Keys.read('g h')],
            character: 'setting',
        },
    ],
);

shortcuts.press({ key: 's', code: 'KeyS', held: ['Meta'] }, 0); // { name: 'act', does: 'save' }
shortcuts.press({ key: 'g', code: 'KeyG' }, 10); // { name: 'begun' }
shortcuts.press({ key: 'h', code: 'KeyH' }, 20); // { name: 'act', does: 'home' }
shortcuts.help('apple', english)[0]?.keys; // [{ shown: '⌘S', spoken: 'Command S', aria: 'Meta+S' }]
```

- A key is known by what it writes, `s` or `Enter`, or by where it is,
  `at:KeyW`. `Primary` is Command on an Apple keyboard and Control on any
  other. A sequence is a few strokes with a space between them.
- The constructor refuses a list with a clash, and a shortcut whose keys
  the system or a screen reader keeps. One that a browser uses is refused
  until it says `takesOver`, and one of characters alone until it says how
  WCAG 2.2, 2.1.4 is met. A `ShortcutError` has the `kind` and the places.
- `press` answers `passed` where the key is nobody's, and else `kept`,
  `begun` or `act`, for which the event's `preventDefault` is called. An
  application that leaves one it is to act on to the browser says so by
  `decline`, and the browser has the key for as long as it is down.
- `open` and `close` say which scopes are open. The last opened covers the
  others. Each part of a page that holds one calls both once, and it is open
  until the last of them lets go.
- `turn`, `remap` and `restore` are for a settings page. `keys` gives what
  a person chose, and each is kept by its `toString`.
- `help` writes the whole list as a platform shows it, as it is said, and
  as `aria-keyshortcuts` takes it. The words are the caller's; `english`
  has the English ones.

A press is made from an event so. What is typed goes to the innermost
element the event was sent to, which `inputOf` is asked of. A browser sends
a `keydown` with no `key` to a field it fills in, which is no press:

```ts
import { MODIFIERS, inputOf } from '@nightworksio/lunarlight-shortcuts';

const [at] = event.composedPath();
const element = at instanceof HTMLElement ? at : document.body;
const type = element instanceof HTMLInputElement ? element.type : '';
const press = {
    key: event.key,
    code: event.code,
    held: MODIFIERS.filter((one) => one !== 'Primary' && event.getModifierState(one)),
    altGraph: event.getModifierState('AltGraph'),
    typing: inputOf(element.tagName, type, element.isContentEditable),
    repeated: event.repeat,
    composing: event.isComposing,
    keyCode: event.keyCode,
};
```

## The runtime's Unicode

A key's capital and small letter are the runtime's own `toUpperCase` and
`toLowerCase`, by the Unicode the engine was built with, where the Rust
crate maps case by its toolchain's. Case mapping is left to the runtime,
which a table of its own would make large.

A runtime whose Unicode is older than the unicode crate's, 17.0.0, can
answer otherwise of a character a later version added.
`tools/runtime.test.ts` fails on such a runtime.
