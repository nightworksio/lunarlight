//! The fields that hold a URL as a `SecretText`.
//!
//! A `SecretText` prints its plain pieces as they are, since a header's
//! value is one as often as a URL is. In a URL a credential is given as
//! plain text by mistake, so a type that holds one shows it by
//! `SecretText::without_credentials`, in a `Debug` written by hand, and a
//! derive over it is a finding.
//!
//! It goes by the name of the field, or of the variant or the tuple struct
//! that holds the text alone, as `At(SecretText)` does. An alias of the type
//! would hide a field from it, so one is a finding itself.
//!
//! Not seen are a URL under a name that says none, one a `Debug` written by
//! hand prints as it is, and one held as a `String`. A `String` is a text
//! that somebody read as plain, such as the address of a build's log that a
//! forge answers: the forge shows it to whoever reads the page, most are no
//! more than a name for a person to follow, and holding each to this rule
//! would hide what a log is read for. What a request is sent to is a
//! `SecretText`, and is seen.

use proc_macro2::TokenTree;

use super::{Rule, Scanner, is_punct, line, trees, words};

impl Scanner<'_> {
    /// Judges `kept`, what the field, the variant or the tuple struct `name`
    /// holds, in a type that derives `Debug` or `Serialize`.
    pub(super) fn address(&mut self, name: &TokenTree, kept: &[TokenTree]) {
        let named = name.to_string();
        if shown_whole(&named, kept) {
            self.find(line(name), Rule::Leak, refusal(&named));
        }
    }

    /// Judges the alias whose `type` is at `at`: none is of `SecretText`
    /// itself.
    pub(super) fn alias(&mut self, tokens: &[TokenTree], at: usize) {
        let rest = tokens.get(at..).unwrap_or_default();
        let mut parts = rest.split(|tree| is_punct(Some(tree), ';'));
        let of = parts
            .next()
            .and_then(|item| item.rsplit(|tree| is_punct(Some(tree), '=')).next())
            .unwrap_or_default();
        let path = of
            .iter()
            .all(|tree| matches!(tree, TokenTree::Ident(_)) || is_punct(Some(tree), ':'));
        if let (true, Some(last)) = (path, of.last().filter(|last| holds_text(last))) {
            self.find(
                line(last),
                Rule::Leak,
                "an alias of SecretText hides a field that holds a URL from the rules; name the type itself".to_owned(),
            );
        }
    }
}

/// The words that, last in the name of a field or a variant, say it holds a
/// URL.
const ADDRESSES: &[&str] = &[
    "address", "at", "base", "callback", "endpoint", "feed", "hook", "href", "link", "location",
    "next", "origin", "page", "proxy", "realm", "redirect", "site", "target", "uri", "url",
    "webhook",
];

/// Whether a field or a variant named `name`, of the type `kept`, holds a URL whose plain
/// text a derive prints.
pub(super) fn shown_whole(name: &str, kept: &[TokenTree]) -> bool {
    words(name)
        .last()
        .is_some_and(|last| ADDRESSES.contains(&last.as_str()))
        && kept.iter().any(holds_text)
}

/// What a finding says of the field `name`.
pub(super) fn refusal(name: &str) -> String {
    format!(
        "`{name}` holds a URL as a SecretText and its type derives Debug, Display or Serialize, which prints its plain text; show it by SecretText::without_credentials"
    )
}

fn holds_text(tree: &TokenTree) -> bool {
    match tree {
        TokenTree::Ident(ident) => ident == "SecretText",
        TokenTree::Group(inner) => trees(inner.stream()).iter().any(holds_text),
        TokenTree::Punct(_) | TokenTree::Literal(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use proc_macro2::TokenStream;

    use super::*;

    fn whole(name: &str, kept: &str) -> bool {
        let kept: TokenStream = kept.parse().unwrap();
        shown_whole(name, &trees(kept))
    }

    #[test]
    fn a_url_held_as_a_text_is_shown_whole_by_a_derive() {
        assert!(whole("url", "SecretText"));
        assert!(whole(
            "feed_address",
            "Option<lunarlight_secret::SecretText>"
        ));
        assert!(whole("target", "(String, SecretText)"));
        assert!(whole("At", "SecretText"));
        assert!(whole("ProxyUrl", "Option<SecretText>"));
    }

    #[test]
    fn a_name_that_says_no_url_or_a_type_that_prints_none_is_not() {
        assert!(!whole("title", "SecretText"));
        assert!(!whole("url_title", "SecretText"));
        assert!(!whole("url", "Secret<String>"));
        assert!(!whole("url", "String"));
    }
}
