# lunarlight-named

Layer 0, base: a closed set of values, each written as one name and
found again by it, the known name a misspelt one most likely meant, a
name split into its words and written in a case, and a name held to an
alphabet and a bound.

A format, a language, a casing, a forge: a component lists the values
it knows as an enum, writes each as one name, the same in every language
and in the vectors, and reads a name a caller or a file wrote back into
its value.

Finding the value is the same three lines for every such set, and a set
that writes them its own way finds a name another set would not.
`named!` writes them once, from what the set already has: its values in
a constant `ALL`, and a method `name` that writes one.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Round,
    Square,
}

impl Shape {
    /// Every shape.
    pub const ALL: [Self; 2] = [Self::Round, Self::Square];

    /// The shape's name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Round => "round",
            Self::Square => "square",
        }
    }
}

lunarlight_named::named!(Shape);

assert_eq!(Shape::named("square"), Some(Shape::Square));
assert_eq!(Shape::named("Square"), None);
```

`ALL` stays an array and `name` a `const fn` of the set's own, so a set
keeps what it had and gains only `named` and `nearest`: nothing has to
bring a trait into scope to call them.

A set whose values hold nothing is written whole by `set!`: each
value with its name beside it, and `ALL`, `name`, `named` and `nearest`
from them, so that a value added is in `ALL` and has a name, and no
test has to find one left out.

```rust
lunarlight_named::set! {
    /// A shape.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Shape {
        /// A circle.
        Round = "round",
        /// Four sides alike.
        Square = "square",
    }
}

assert_eq!(Shape::ALL, [Shape::Round, Shape::Square]);
assert_eq!(Shape::Square.name(), "square");
assert_eq!(Shape::named("round"), Some(Shape::Round));
```

A name nobody knows is refused best with the name that was meant:
`nearest` finds it among any known names, within a `Budget` of
edits, and `Set::nearest` among a set's.

`within` is the count under them: the edits between two texts
already split into characters, where they are at most a bound, in work
that grows with the bound and not with the square of the length.

A budget and a distance are counted in characters, Unicode scalar
values, never in bytes; only ASCII's letters are compared without their
case; and of two names equally near, one the misspelt name is the start
of wins, and then the first listed.

```rust
use lunarlight_named::{Budget, nearest};

let known = ["newCode", "trees", "uncovered"];
assert_eq!(nearest("newcode", known, Budget::STANDARD), Some("newCode"));
assert_eq!(nearest("tress", known, Budget::STANDARD), Some("trees"));
assert_eq!(nearest("workers", known, Budget::STANDARD), None);
```

A name is written in the case of whoever reads it: `user_id` in one
language is `userId` in the next, and a text is told from a name by its
being several words joined. `words` finds the words of a name however
it is written, and a `Casing` joins them again, so every component
that writes a name or asks whether a text is one splits it the same way.

```rust
use lunarlight_named::{Casing, words};

assert_eq!(words("XMLHttpRequest"), ["XML", "Http", "Request"]);
assert_eq!(Casing::Snake.of("HTTPServer"), "http_server");
assert_eq!(Casing::Pascal.of("user_id"), "UserId");
```

A name a component keeps, a queue's or a workflow's, is held to the
bytes every host takes: `held` asks whether a text is one, not empty,
no longer than a bound, and each byte one an alphabet takes at its
place, and says why not as a `HeldKind`, and where. So every
component refuses such a name for the same reasons, by the same words.

```rust
use lunarlight_named::{HeldKind, held};

let lower = |_: usize, byte: u8| byte.is_ascii_lowercase();
assert_eq!(held("mail", 63, lower), Ok(()));
assert_eq!(held("Mail", 63, lower), Err((HeldKind::Character, 0)));
assert_eq!(HeldKind::TooLong.name(), "too_long");
```

The answers are in `vectors/named/`, for every implementation that
reads them.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
