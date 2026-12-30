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
        (
            Source::Sha384([0; 48]),
            "'sha384-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA'",
        ),
        (
            Source::Sha512([0; 64]),
            "'sha512-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=='",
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

#[test]
fn what_a_page_asks_over_tls_its_trusted_types_and_where_it_reports_follow_the_directives() {
    let name = |text| PolicyName::new(text).unwrap();
    let policy = Csp::new()
        .report_to(ReportGroup::new("csp-endpoint").unwrap())
        .trusted_types([name("dompurify"), name("Lit#html=1_/@.%")])
        .requiring_trusted_types()
        .upgrading_insecure_requests()
        .set(Directive::DefaultSrc, [Source::SelfOnly]);
    assert_eq!(
        policy.write(None),
        "default-src 'self'; upgrade-insecure-requests; \
         require-trusted-types-for 'script'; \
         trusted-types dompurify Lit#html=1_/@.%; report-to csp-endpoint"
    );
    assert_eq!(
        Csp::new().trusted_types([]).write(None),
        "trusted-types 'none'"
    );
    assert_eq!(
        Csp::new().upgrading_insecure_requests().write(None),
        "upgrade-insecure-requests"
    );
    assert_eq!(
        Csp::new().requiring_trusted_types().write(None),
        "require-trusted-types-for 'script'"
    );
    let reported = Csp::new().report_to(ReportGroup::new("a").unwrap());
    assert_eq!(reported.write(None), "report-to a");
    let again = reported.report_to(ReportGroup::new("b").unwrap());
    assert_eq!(again.write(None), "report-to b");
}

#[test]
fn who_may_frame_a_page_is_a_directive_left_out_where_the_caller_writes_it() {
    let policy = Csp::new()
        .set(Directive::FrameAncestors, [Source::SelfOnly])
        .set(Directive::ImgSrc, [Source::Data]);
    assert_eq!(Directive::FrameAncestors.name(), "frame-ancestors");
    assert_eq!(policy.write(None), "frame-ancestors 'self'; img-src data:");
    assert_eq!(
        policy.written(None, Some(Directive::FrameAncestors)),
        "img-src data:"
    );
    assert_eq!(
        policy.written(None, Some(Directive::ScriptSrc)),
        policy.write(None)
    );
}

#[test]
fn a_name_is_held_to_its_grammar() {
    for kept in ["a", "*", "csp-endpoint", "a.b_c-d*0", "*a"] {
        assert_eq!(ReportGroup::new(kept).unwrap().as_str(), kept);
    }
    for refused in [
        "", "A", "0a", "-a", "_a", ".a", "a b", "a;b", "a,b", "aB", "é",
    ] {
        assert_eq!(ReportGroup::new(refused), Err(NameError), "{refused:?}");
    }
    for kept in ["a", "A", "0", "dompurify", "-#=_/@.%", "Lit#html"] {
        assert_eq!(PolicyName::new(kept).unwrap().as_str(), kept);
    }
    for refused in ["", "a b", "a;b", "a,b", "'none'", "*", "a\tb", "é"] {
        assert_eq!(PolicyName::new(refused), Err(NameError), "{refused:?}");
    }
    assert_eq!(NameError.kind(), "name");
    assert!(NameError.to_string().contains("name"));
}
