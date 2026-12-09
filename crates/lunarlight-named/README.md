# lunarlight-named

Layer 0, base: a closed set of values, each written as one name and
found again by it.

A format, a language, a casing, a forge: a component lists the values
it knows as an enum, writes each as one name, the same in every language
and in the vectors, and reads a name a caller or a file wrote back into
its value. Finding the value is the same three lines for every such set,
and a set that writes them its own way finds a name another set would
not. `named!` writes them once, from what the set already has: its
values in a constant `ALL`, and a method `name` that writes one.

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
keeps what it had and gains only `named`: nothing has to bring a trait
into scope to call it.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
