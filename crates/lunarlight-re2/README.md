# lunarlight-re2

Layer 1, values: a regular expression in RE2's syntax, as Go's
`regexp/syntax` parses it with the flags `regexp.Compile` gives it,
written as the Rust expression that matches the same text.

A forge's CODEOWNERS file and a query of a metric's labels are written
by people who test them against a program in Go. The `regex` crate reads
nearly the same syntax, and the edges where it differs change what
matches, so `rust` writes each part out rather than passing it on:

- `\d`, `\s`, `\w` and `\b` are ASCII in Go and Unicode in Rust, so they
  are written as their ASCII classes, and `\b` as Rust's ASCII word
  boundary;
- inside a class, Go reads `[`, `&&`, `--` and `~~` as characters, which
  Rust reads as a nested class and set operations, so every member is
  written as an escape;
- Go reads `\Q…\E`, octal escapes and a `{` that opens no repetition,
  and Rust does not, so each is written as the characters it stands for;
- Rust reads `a**`, `x{2}{3}`, `\<` and the flags `x`, `u` and `R`, which
  Go refuses, so they are refused here too, as is `(a{40}){40}`, whose
  repetitions within one another make more than a thousand;
- Go takes a group's name that starts with a digit, and one name given
  to two groups, which Rust refuses, so every group is written as a
  plain `(`, its name answered beside the text by `written`;
- Go repeats the item before flags set alone, as `a(?i)*`, and Rust
  repeats nothing after them, so such flags are written after the
  repetition that follows them.

What this does not read is refused with a reason, never read another
way: a Unicode class, `\pL` or `\p{Greek}`, is refused, as its tables
are not carried.

The answer is a text, and what compiles it is the caller's: the bounds
on the compiled expression are set where it is built. Writing one takes
time linear in its length. The answers of Go's own tests are in
`vectors/re2/`, for every implementation that reads them.

With the `problem` feature, which is off by default, an `Error`
explains itself as a `lunarlight_problem::Problem`.

```rust
use lunarlight_re2::rust;
use regex::Regex;

// A label's matcher is anchored at both ends.
let written = rust(r"^(?:\d{3}|[a[]+)$")?;
let expression = Regex::new(&written)?;
assert!(expression.is_match("404"));
assert!(expression.is_match("[a"));
assert!(!expression.is_match("٣٣٣"));

let refused = rust("a**").unwrap_err();
assert_eq!(refused.kind(), "not_re2");
```

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
