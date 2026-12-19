use super::*;

#[test]
fn a_domain_is_lower_case_labels_and_not_an_address() {
    for domain in [
        "example.org",
        "localhost",
        "a-b.example",
        "xn--bcher-kva.example",
        "1password.com",
    ] {
        assert!(is_domain(domain), "{domain}");
    }
    let longest = format!(
        "{}.{}.{}.{}",
        "a".repeat(63),
        "b".repeat(63),
        "c".repeat(63),
        "d".repeat(61)
    );
    assert_eq!(longest.len(), 253);
    assert!(is_domain(&longest));
    for domain in [
        "",
        "Example.org",
        "example.org.",
        ".example.org",
        "example..org",
        "-example.org",
        "example-.org",
        "exa_mple.org",
        "127.0.0.1",
        "example.123",
        "example.0x7f",
        "example.0X",
        &"a".repeat(64),
        &format!("{longest}a"),
    ] {
        assert!(!is_domain(domain), "{domain}");
    }
}

#[test]
fn an_origin_is_written_as_a_browser_or_an_app_writes_one() {
    let app = format!("android:apk-key-hash:{}", "A".repeat(43));
    for origin in [
        "https://example.org",
        "https://login.example.org:8443",
        "https://example.org:1",
        "https://example.org:65535",
        "http://localhost",
        "http://localhost:3000",
        "http://app.localhost:8080",
        &app,
    ] {
        assert!(is_origin(origin, true), "{origin}");
    }
    assert!(!is_origin(&app, false));
    for origin in [
        "example.org",
        "https://example.org/",
        "https://example.org:443",
        "http://localhost:80",
        "https://example.org:0",
        "https://example.org:080",
        "https://example.org:65536",
        "https://example.org:",
        "https://example.org:x",
        "https://user@example.org",
        "http://example.org",
        "http://localhostx",
        "https://127.0.0.1",
        "HTTPS://example.org",
        "android:apk-key-hash:AAAA",
        &format!("android:apk-key-hash:{}B", "A".repeat(42)),
        &format!("android:apk-key-hash:{}=", "A".repeat(43)),
    ] {
        assert!(!is_origin(origin, true), "{origin}");
    }
}
