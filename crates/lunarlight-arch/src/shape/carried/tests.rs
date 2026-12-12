use proc_macro2::TokenStream;

use super::*;
use crate::layout::{Role, Row, Table};
use crate::shape::tests::{Scratch, TABLE};
use crate::shape::{findings as shape_findings, items};

/// The lines of `text` the rule names, as a file of a core crate.
fn carried_in(text: &str) -> Vec<usize> {
    let stream: TokenStream = text.parse().expect("the text is Rust");
    findings(&items("src/lib.rs", &trees(stream)))
        .into_iter()
        .map(|finding| finding.line)
        .collect()
}

#[test]
fn a_credential_s_header_built_from_a_raw_secret_is_named() {
    let text = "fn a(t: Secret<String>) -> Request {\n\
        request.header(\"Authorization\", SecretText::secret(t))\n\
        }\n\
        fn b(t: &Secret<String>, request: Request) -> Request {\n\
            if let Some(t) = t {\n\
                let token = SecretText::secret(t.clone());\n\
                return request.replacing(\"X-Amz-Security-Token\", token);\n\
            }\n\
            request\n\
        }\n\
        fn c(key: Secret<String>) -> Option<(&'static str, SecretText)> {\n\
            Some((\"X-Api-Key\", SecretText::plain(\"k=\").then_secret(key)))\n\
        }\n\
        fn d(headers: &mut Headers, key: &Secret<String>) {\n\
            headers.add(\"JOB-TOKEN\", SecretText::plain(key.expose().clone()));\n\
            headers.set(\"Proxy-Authorization\", SecretText::plain(format!(\"Basic {key}\")));\n\
        }\n\
        impl Client {\n\
            fn e(&self) -> Request {\n\
                self.request.header(\"authorization\", SecretText::secret(Secret::new(self.t.clone())))\n\
            }\n\
        }\n\
        fn f(t: String) -> Request {\n\
            let mut kept = wrapped(Secret::new(t));\n\
            request.header(\"X-Token\", kept)\n\
        }\n\
        fn g(t: Secret<String>, u: Secret<String>) -> Result<Handshake, CredentialError> {\n\
            Ok(handshake.header(\"authorization\", Credential::new(t)?.under(\"Bot\").then_secret(u)))\n\
        }\n";
    assert_eq!(carried_in(text), [2, 7, 12, 15, 16, 20, 25, 28]);
}

#[test]
fn a_header_written_from_a_credential_or_another_s_value_is_not() {
    let text = "fn a(token: &Credential, key: &Credential) -> Request {\n\
            request\n\
                .header(\"Authorization\", token.under(\"Bearer\"))\n\
                .header(\"X-Postmark-Server-Token\", key.value())\n\
                .replacing(\"Authorization\", signature.authorization())\n\
                .header(\"Content-Type\", SecretText::secret(x))\n\
                .header(NAME, SecretText::secret(x))\n\
        }\n\
        fn b(t: Secret<String>) -> Secret<String> {\n\
            Secret::named(\"TOKEN\", format!(\"{}\", t.expose()))\n\
        }\n\
        const HOLDS: &[&str] = &[\"Hold\", \"Authorization\", \"Reserve\"];\n\
        fn c(t: Secret<String>, token: &Credential) -> Request {\n\
            let value = SecretText::secret(t);\n\
            let value = token.value();\n\
            let (pair, _) = (SecretText::secret(t), 1);\n\
            let exposed = token.value();\n\
            let unset;\n\
            let bot = Credential::new(Secret::new(t.expose().clone()))?.under(\"Bot\");\n\
            request.header(\"Authorization\", value).header(\"Authorization\", pair).header(\"Authorization\", exposed).header(\"Authorization\", unset).header(\"Authorization\", bot)\n\
        }\n\
        #[cfg(test)]\n\
        fn d(t: Secret<String>) -> Request {\n\
            request.header(\"Authorization\", SecretText::secret(t))\n\
        }\n\
        mod inner {\n\
            fn e(t: Secret<String>) -> Request {\n\
                request.header(\"Authorization\", SecretText::secret(t))\n\
            }\n\
        }\n";
    assert_eq!(carried_in(text), [28], "the inner module's alone, once");
}

#[test]
fn a_let_binds_what_follows_its_equals_sign_alone() {
    // Neither the name a `let` binds nor the type it is given builds the
    // value, though one reads like an `expose…` call.
    let text = "fn a() -> Request {\n\
            let mut exposed = String::from(\"Bearer fixed\");\n\
            let value: exposed::Fixed = Fixed::default();\n\
            request.header(\"Authorization\", exposed).header(\"X-Api-Key\", value)\n\
        }\n";
    assert_eq!(carried_in(text), [] as [usize; 0]);
}

#[test]
fn a_macro_other_than_format_builds_no_secret() {
    let text = "fn a() -> Request {\n\
            request\n\
                .header(\"Authorization\", concat!(\"Basic \", \"fixed\"))\n\
                .header(\"X-Api-Key\", HeaderValue::from_static(\"fixed\").format())\n\
        }\n";
    assert_eq!(carried_in(text), [] as [usize; 0]);
}

#[test]
fn a_name_carries_a_credential_by_its_words() {
    let named = |text: &str| {
        header(
            &text
                .parse::<TokenStream>()
                .unwrap()
                .into_iter()
                .next()
                .unwrap(),
        )
    };
    for name in [
        "Authorization",
        "proxy-authorization",
        "X-Api-Key",
        "X-Postmark-Server-Token",
        "JOB-TOKEN",
        "X_Api_Key",
        "Cookie",
    ] {
        assert_eq!(named(&format!("{name:?}")).as_deref(), Some(name), "{name}");
    }
    for text in [
        "\"Content-Type\"",
        "\"X-Token-Type\"",
        "\"\"",
        "\"Authorization header\"",
        // Its last word is a credential's, but a space is in no header's
        // name.
        "\"X Session_Token\"",
        "r\"Authorization\"",
        "b\"Authorization\"",
        "Authorization",
        "1",
    ] {
        assert_eq!(named(text), None, "{text}");
    }
}

#[test]
fn the_finding_says_how_the_header_is_written_instead() {
    let stream: TokenStream = "fn a() { r.header(\"Authorization\", SecretText::secret(t)) }"
        .parse()
        .unwrap();
    let found = findings(&items("src/send.rs", &trees(stream)));
    assert_eq!(
        found.iter().map(ToString::to_string).collect::<Vec<_>>(),
        [
            "src/send.rs:1: `Authorization` carries a credential, and its value is built here from a raw secret; write it from a `lunarlight_http::Credential`, checked when it was given, as `value()` or `under(…)`"
        ]
    );
    assert_eq!(
        found.first().map(|finding| finding.rule),
        Some(Rule::Carried)
    );
}

#[test]
fn http_writes_a_credential_s_header_as_it_likes() {
    const ROWS: &[Row<u8>] = &[
        Row::new("core", 0, Role::Core),
        Row::new("http", 0, Role::Core),
    ];
    let scratch = Scratch::new("carried");
    let writes = "#![deny(clippy::arithmetic_side_effects)]\nfn a(t: Secret<String>) -> Request {\n    r.header(\"Authorization\", SecretText::secret(t))\n}\n";
    scratch.write("crates/core/src/lib.rs", writes);
    scratch.write("crates/http/src/lib.rs", writes);
    let table = Table {
        rows: ROWS,
        ..TABLE
    };
    let found = shape_findings(
        &table,
        &scratch.workspace(vec![scratch.package("core"), scratch.package("http")]),
    )
    .expect("every file is read");
    assert_eq!(
        found
            .iter()
            .map(|finding| (finding.file.as_str(), finding.line, finding.rule))
            .collect::<Vec<_>>(),
        [("crates/core/src/lib.rs", 3, Rule::Carried)]
    );
}
