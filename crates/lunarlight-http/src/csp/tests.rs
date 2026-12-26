use super::*;

/// The host name `text`.
fn host(text: &str) -> HostName {
    HostName::new(text).unwrap()
}

/// What `script-src` of `source` alone is written as, with a nonce of
/// zeros.
fn one(source: Source) -> String {
    let nonce = Nonce::of([0; 16]);
    Csp::new()
        .set(Directive::ScriptSrc, [source])
        .write(Some(&nonce))
}

#[test]
fn each_source_is_written_as_the_standard_writes_it() {
    let written = [
        (Source::SelfOnly, "'self'"),
        (Source::Https, "https:"),
        (Source::Data, "data:"),
        (Source::Blob, "blob:"),
        (Source::Host(host("CDN.Example.")), "cdn.example"),
        (
            Source::HostAt(host("cdn.example"), 8443),
            "cdn.example:8443",
        ),
        (Source::Under(host("Example.com")), "*.example.com"),
        (Source::Nonce, "'nonce-AAAAAAAAAAAAAAAAAAAAAA=='"),
        (
            Source::Sha256([0; 32]),
            "'sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA='",
        ),
        (Source::StrictDynamic, "'strict-dynamic'"),
        (Source::WasmUnsafeEval, "'wasm-unsafe-eval'"),
        (Source::UnsafeInline, "'unsafe-inline'"),
        (Source::UnsafeEval, "'unsafe-eval'"),
    ];
    for (source, expected) in written {
        assert_eq!(one(source), format!("script-src {expected}"));
    }
}

#[test]
fn a_nonce_the_answer_does_not_have_is_left_out() {
    let policy = Csp::new()
        .set(Directive::ScriptSrc, [Source::SelfOnly, Source::Nonce])
        .set(Directive::StyleSrc, [Source::Nonce]);
    assert_eq!(policy.write(None), "script-src 'self'; style-src 'none'");
}

#[test]
fn a_directive_set_again_keeps_its_place_and_one_left_out_is_gone() {
    let policy = Csp::new()
        .set(Directive::DefaultSrc, [Source::SelfOnly])
        .set(Directive::ImgSrc, [Source::Data])
        .set(Directive::DefaultSrc, []);
    assert_eq!(policy.write(None), "default-src 'none'; img-src data:");
    let left = policy.without(Directive::DefaultSrc);
    assert_eq!(left.write(None), "img-src data:");
    assert_eq!(Csp::new().write(None), "");
    assert_eq!(Csp::new(), Csp::default());
}

#[test]
fn a_nonce_is_shown_as_its_redaction_and_read_as_it_is() {
    let nonce = Nonce::of([0xFF; 16]);
    assert_eq!(nonce.as_str(), "/////////////////////w==");
    assert_eq!(format!("{nonce:?}"), "Nonce([REDACTED])");
}
