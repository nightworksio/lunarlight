# lunarlight-redact

Removing credentials from text, JSON and streams in Python, with the engine
of the Rust crate `lunarlight-redact`, reached through `lunarlight-native`.

```python
from lunarlight.redact import Redactor, Report
from lunarlight.secret import Secret

redactor = Redactor(known=[Secret.named("DATABASE", "hunter2")])
report = Report()
redactor.text("password=hunter2 sent", report)  # 'password=[REDACTED] sent'
redactor.value({"token": "abc"})  # {'token': '[REDACTED]'}
# report counts what each rule took out, by the rule's name
```

Three kinds of rule work together in a `Redactor`: by key (`Keys`), by
shape (`Shape`, with the shapes that ship in `Shape.standard()`) and by
known value (a list of `Secret`s). Whatever is left out is what ships: the
marker `[REDACTED]`, the keys of the credential and private-content sets,
and every standard shape.

Four promises hold for every rule: the rules read the text as it arrived;
redacting twice is redacting once; a `Stream`, from `redactor.stream()`,
answers as `text` does wherever its bytes were cut; and twice the text is
twice the work, whatever is in it.

With `named_known=True`, a known value with a name is written as
`[REDACTED:NAME]`, so a log says which secret was withheld without showing
it. A name is shown where it is 1 to 64 ASCII letters, digits, `-`, `.` and
`_`; any other, or none, is written as the marker, and so is one marker for
values of different names.

`replaced={"<user>": [name]}` writes a text of its own in place of the secrets
listed under it. With `shortest_known=4`, no known value of fewer characters
is looked for, as a short one stands in every text: it is shown, and
`redactor.left_out` names each.

With `references=Keys.none().named("secret")`, a secret's name under one
of those keys (`secret = "API_TOKEN"`) is left, and so is a marker
`[REDACTED:API_TOKEN]` standing alone, a name being words of capitals and
digits joined by `_`.

`handed` are `Secret`s you show a person on purpose, a token or a signed
link, each left, matched exactly, where it stands alone. A known value is
never left by a name, and what reaches past a value handed goes.

With `marker_key`, a `Secret` of 32 random bytes or more, each marker is
drawn from its value, `[REDACTED:~1f0c9ae2]`, so two places that held one
secret can be told to be the same. No guess can be tried without the key, or
without having a text of one's own redacted with it.
`Secret(secrets.token_urlsafe(32))` is a key for one process.

`redactor.scan(text)` says what leaked: a `Sighting` for each secret, with
the `rule` that found it and the `offset` and `line` it starts at, and
nothing of the secret.

Beside the redactor:

- `Gate(secrets)` checks a text once more, for the secrets you hold,
  before it is written, and hands back a `Checked` text or raises `Leak`.
  It shares no code with the redactor.
- `spellings(secret)` is a known value as written and as Base64 writes it,
  each a secret to hand a redactor. A redactor finds a value a URL, a form
  or JSON escaped by itself.
- `Keys.holds(name)` answers whether a name alone says that what is under it
  is to be removed, before there is a value: `Keys.credentials().holds("DB_PASSWORD")`.
- `is_reference(name)` answers whether a name is one a redactor leaves as a
  reference, such as `SERVER_TOKEN`, so a program can hold its names to it.
- `Learned(shortest)` holds the values learned while the process runs,
  each until it can no longer be valid by the system's clock, or by the
  clock `timed` gives it; `for_good()` turns the clock off, and every
  value is held for as long as the process runs. Every language lets
  values go by the system's clock by default.
- `Alike` tells whether a recorded value holds what is taken again, where
  a service makes UUIDs, hexadecimal and moments afresh on every run.

Rules that cannot be made raise `RuleError`, with its `kind`; a value with
more than `MOST_VALUES` values raises `TooMany`. Every answer is the
engine's, so it is the answer of the Rust crate, the PHP extension and the
TypeScript package to the cases of `vectors/redact/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
