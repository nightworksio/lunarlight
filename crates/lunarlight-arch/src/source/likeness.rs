//! What is only called a secret.
//!
//! The rule over what a derive prints goes by the last name of a type: a
//! field of a `Secret`, a `SecretText` or a `Credential` redacts. That
//! holds while nothing else goes by one of those names, so a type of one of
//! them is held to it where it is declared, by [`Scanner::built_over`], and
//! what gives another type the name is a finding here: an alias, and a
//! `use … as`.
//!
//! An `impl`'s own `type Secret = …;` names the type its trait asks for,
//! which is reached through the trait and not by that name alone, so it is
//! no alias.
//!
//! A tuple struct has no field to go by, so it is judged by its own name:
//! `struct ApiKey(String)` holds what it says it holds. Only one over text
//! or bytes is refused, since a type of the workspace's own inside it is
//! judged where it is declared.
//!
//! Not seen are a type of one of the names that a crate from outside the
//! workspace declares, and a tuple struct over such a crate's own text.

use proc_macro2::{Delimiter, TokenTree};

use super::tokens::{after_prelude, group, is_ident, is_punct, line};
use super::{BUILT_OVER_SECRETS, Rule, SECRET_TYPES, Scanner, credential, holds_secret, plain};

/// Where the redacting types themselves are declared, over the value they
/// keep.
const HOME: &str = "crates/lunarlight-secret/src/";

/// The types whose values a derive prints as they are, and that a
/// credential is held in when nothing redacts it.
const SHOWN: &[&str] = &[
    "String", "str", "u8", "u128", "Bytes", "OsString", "CString",
];

/// Whether the rules take a type called `name` for one that redacts.
fn redacts(name: &str) -> bool {
    SECRET_TYPES.contains(&name) || BUILT_OVER_SECRETS.contains(&name)
}

/// Whether the brace at `at` is the body of an `impl`: the item it ends
/// starts with that word, after its attributes and an `unsafe`.
pub(super) fn implements(tokens: &[TokenTree], at: usize) -> bool {
    let before = tokens.get(..at).unwrap_or_default();
    let from = before
        .iter()
        .rposition(|tree| {
            is_punct(Some(tree), ';') || group(Some(tree), Delimiter::Brace).is_some()
        })
        .map_or(0, |last| last + 1);
    let start = after_prelude(before, from);
    let start = start + usize::from(is_ident(before.get(start), "unsafe"));
    is_ident(before.get(start), "impl")
}

impl Scanner<'_> {
    /// Whether the type declared as `name` in this file is held to hold
    /// nothing but secrets.
    pub(super) fn promises(&self, name: &str) -> bool {
        redacts(name) && !self.file.starts_with(HOME)
    }

    /// Judges the alias whose `type` is at `at`: one of a redacting type's
    /// name is of a type that redacts.
    pub(super) fn likeness(&mut self, tokens: &[TokenTree], at: usize) {
        let Some(name @ TokenTree::Ident(ident)) = tokens.get(at + 1) else {
            return;
        };
        if self.within_impl || !redacts(&ident.to_string()) {
            return;
        }
        let of: Vec<TokenTree> = tokens
            .iter()
            .skip(at + 2)
            .take_while(|tree| !is_punct(Some(tree), ';'))
            .skip_while(|tree| !is_punct(Some(tree), '='))
            .cloned()
            .collect();
        if !holds_secret(&of, true) {
            self.find(line(name), Rule::Leak, refusal(&ident.to_string()));
        }
    }

    /// Judges the `as` at `at`: what it renames to a redacting type's name
    /// is called by one already.
    pub(super) fn renamed(&mut self, tokens: &[TokenTree], at: usize) {
        let Some(name @ TokenTree::Ident(ident)) = tokens.get(at + 1) else {
            return;
        };
        let of = at.checked_sub(1).and_then(|before| tokens.get(before));
        let redacting =
            matches!(of, Some(TokenTree::Ident(before)) if redacts(&before.to_string()));
        if redacts(&ident.to_string()) && !redacting {
            self.find(line(name), Rule::Leak, refusal(&ident.to_string()));
        }
    }

    /// Judges the tuple struct `name`, over `held`, that derives what
    /// prints it.
    pub(super) fn tuple(&mut self, name: &TokenTree, held: &[TokenTree]) {
        let named = name.to_string();
        let kept = held.get(after_prelude(held, 0)..).unwrap_or_default();
        if credential(&named)
            && shown(kept)
            && !holds_secret(kept, true)
            && !plain::holds_none(&named, kept)
        {
            self.find(
                line(name),
                Rule::Leak,
                format!(
                    "`{named}` may be a credential and derives Debug, Display or Serialize over its text; hold it in a Secret or a SecretText"
                ),
            );
        }
    }
}

/// Whether what is `held` is, or wraps, a type of [`SHOWN`].
fn shown(held: &[TokenTree]) -> bool {
    super::flat(held)
        .iter()
        .any(|tree| SHOWN.iter().any(|name| is_ident(Some(tree), name)))
}

/// What a finding says of another type called `name`.
fn refusal(name: &str) -> String {
    format!(
        "`{name}` names a type here that the rules take for one that redacts, and what it is given to does not; call it by a name of its own"
    )
}

#[cfg(test)]
mod tests {
    use crate::source::{Rule, scan};

    fn leaks(text: &str) -> Vec<usize> {
        scan("crates/lunarlight-a/src/lib.rs", text, false)
            .findings
            .into_iter()
            .filter(|finding| finding.rule == Rule::Leak)
            .map(|finding| finding.line)
            .collect()
    }

    #[test]
    fn no_other_type_is_called_by_a_redacting_type_s_name() {
        for text in [
            "type Secret<T> = T;\n",
            "pub type Credential = String;\n",
            "type Secret<Credential> = String;\n",
            "use std::string::String as SecretText;\n",
            "use a::{Text as Secret, B};\n",
            "pub struct Secret(String);\n",
            "pub struct SecretText { text: String }\n",
            "fn a() -> impl Sized { type Secret = String; }\n",
        ] {
            assert_eq!(leaks(text), [1], "{text}");
        }
    }

    #[test]
    fn a_type_called_by_a_redacting_type_s_name_is_named_with_what_to_do() {
        for text in [
            "type Secret = String;\n",
            "use std::string::String as Secret;\n",
        ] {
            let found = scan("crates/lunarlight-a/src/lib.rs", text, false).findings;
            let leaks = found.iter().filter(|finding| finding.rule == Rule::Leak);
            let said: Vec<_> = leaks.map(|finding| finding.what.as_str()).collect();
            assert_eq!(
                said,
                [
                    "`Secret` names a type here that the rules take for one that redacts, and what it is given to does not; call it by a name of its own"
                ],
                "{text}"
            );
        }
    }

    #[test]
    fn a_type_that_redacts_may_be_called_by_another_s_name() {
        for text in [
            "type Secret = lunarlight_secret::Secret<String>;\n",
            "use lunarlight_secret::Secret as Credential;\n",
            "pub struct Secret(lunarlight_secret::Secret<Vec<u8>>);\n",
            "type Held = String;\n",
            "use std::string::String as Text;\n",
            "fn a() -> u64 { 1_u32 as u64 }\n",
            "#[cfg(test)]\nmod tests {\n    type Secret = String;\n    use a::Text as SecretText;\n}\n",
        ] {
            assert_eq!(leaks(text), [0; 0], "{text}");
        }
    }

    #[test]
    fn the_type_a_trait_asks_an_impl_for_is_no_alias() {
        for before in ["", "struct A;\n", "fn a() {}\n", "#[a]\nunsafe "] {
            let text = format!("{before}impl Guest for A {{\n    type Secret = Held;\n}}\n");
            assert_eq!(leaks(&text), [0; 0], "{text}");
        }
        assert_eq!(
            leaks("impl A for B {\n    fn a() {\n        type Secret = String;\n    }\n}\n"),
            [3],
            "one in a function's body is"
        );
        assert_eq!(
            leaks("impl A {}\ntype Secret = String;\nmod b {\n    type Secret = String;\n}\n"),
            [2, 4],
            "and one after an impl"
        );
    }

    #[test]
    fn the_crate_of_secrets_declares_them_over_their_value() {
        let text = "pub struct Secret<T> {\n    value: Zeroizing<T>,\n}\n";
        let home = scan("crates/lunarlight-secret/src/secret.rs", text, false);
        assert_eq!(home.findings, []);
        assert_eq!(leaks(text), [1]);
    }

    #[test]
    fn a_tuple_struct_named_as_a_credential_redacts_its_text() {
        for text in [
            "#[derive(Debug)]\nstruct ApiKey(String);\n",
            "#[derive(Clone, Display)]\npub struct Token(pub Box<str>);\n",
            "#[derive(Serialize)]\nstruct SigningKey([u8; 32]);\n",
            "#[derive(Debug)]\nstruct Pin(u128);\n",
            "#[derive(Debug)]\nstruct Bearer<'a>(&'a str);\n",
        ] {
            assert_eq!(leaks(text), [2], "{text}");
        }
        for text in [
            "#[derive(Debug)]\nstruct ApiKey(Secret<String>);\n",
            "#[derive(Clone)]\nstruct ApiKey(String);\n",
            "#[derive(Debug)]\nstruct Tokens(pub u8);\n",
            "#[derive(Debug)]\nstruct IdToken(openid::IdToken);\n",
            "#[derive(Debug)]\nstruct Name(String);\n",
        ] {
            assert_eq!(leaks(text), [0; 0], "{text}");
        }
    }
}
