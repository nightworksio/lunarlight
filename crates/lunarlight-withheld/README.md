# lunarlight-withheld

Layer 0, base: another system's words, kept with every credential in them
withheld.

```rust
use lunarlight_withheld::{Quoted, withheld};

let said = "upstream https://ana:not-a-real-one@indexer.example/api refused";
let shown = "upstream https://[REDACTED]@indexer.example/api refused";
assert_eq!(withheld(said), shown);
// An error holds the words in a type only withholding makes.
assert_eq!(Quoted::new(said).as_str(), shown);
```

A service that fails while authenticating says so with the credential in
hand, and that sentence becomes an error's detail, a condition, and a
notification. So the withholding happens here, at the one place every such
sentence can pass through, rather than at the dozens of call sites that
produce them: a rule you have to remember at each of them is a rule that
will be forgotten at one.

In the lowest layer rather than beside any error model or configuration
file: whatever carries a service's own words outward is built above this
crate, and it cannot reach up into a crate above itself to have them
cleaned. `lunarlight-secret`, whose types hold a credential that is known to
be one, stands above it too and hands it on as its `withheld`.

Two shapes arrive here and they are told apart by shape. A settings line is
a name, a separator and a value, and its name is a name: one word, no
spaces, with a value after it rather than a clause. A sentence has a colon
in it because English does.

Reading the front of a sentence as the name of what follows is how "the
indexer refused the key: your subscription has expired" becomes "the indexer
refused the key: `[REDACTED]`", a diagnosis with its diagnosis removed, on
every such error, every time, and how "Unauthorized: the request was
refused" loses its reason to its own first word.

So the two directions are balanced differently on purpose. Where there is a
name to read, the name decides and withholding is the default: that is the
settings surface, and the caller's own allow-list is what answers it,
through `withheld_by`.

Where there is no name, there is no list to consult and every rule is a
guess about somebody else's words: a guess that fires wrongly destroys the
one sentence the operator needed, so `withheld` fires only the narrow
rules that read as configuration wherever they appear.

A log line quotes a request by its path, so the query of a path is one of
those places too: `GET /list?token%3Dx` keeps its path and loses the rest,
and so does a query that is a key. One that holds no key, and a route in it,
is kept, as a path in a sentence is.

What a caller chooses is therefore the list and the marker, never the
splitting: one line cannot be read as a setting on one surface and as a
sentence on another. A rule each call site decides for itself is a rule most
of them will decide differently.

The marker shown in place of a value is `REDACTED` for the functions of
this crate. A project that already shows another wording keeps it with a
`Withholder`.

Where one credential shown costs more than a name lost,
`Withholder::strict` withholds what only may be one as well: what follows
a path segment that holds a credential's word anywhere, and every run of 20
letters and digits or more that holds both.

An error that quotes another system holds its words in a `Quoted`, which
can only be made by withholding them, so every such error withholds by the
same rule. A message that is kept to be told in another language is a
`QuotedSaid`, for the same reason.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
