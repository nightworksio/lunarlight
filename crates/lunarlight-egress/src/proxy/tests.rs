use lunarlight_secret::{Secret, SecretText};

use super::{NotAProxy, ProxyFault};
use crate::Policy;

fn url(text: &str) -> SecretText {
    SecretText::secret(Secret::new(text.to_owned()))
}

fn refused(policy: &Policy, text: &str) -> NotAProxy {
    policy.proxy_at(&url(text)).unwrap_err()
}

#[test]
fn a_proxy_over_tls_is_told_who_asks_and_shows_none_of_it() {
    let at = Policy::STANDARD
        .proxy_at(&url("https://user:pa%2Fss@[2001:db8::1]:8443"))
        .unwrap();
    assert_eq!(at.host(), "2001:db8::1");
    assert_eq!(at.port(), 8443);
    assert!(at.secured());
    let told = at.authorization().unwrap();
    // The password is read as the URL escapes it: `pa/ss`.
    assert_eq!(told.expose().to_string(), "Basic dXNlcjpwYS9zcw==");
    assert_eq!(told.redacted(), "Basic [REDACTED]");
    let shown = format!("{at:?}");
    assert!(!shown.contains("pa/ss") && !shown.contains(&told.expose().to_string()));
}

#[test]
fn a_port_left_out_is_the_scheme_s() {
    let plain = Policy::STANDARD
        .proxy_at(&url("http://proxy.example"))
        .unwrap();
    assert_eq!((plain.port(), plain.secured()), (80, false));
    assert!(plain.authorization().is_none());
    let secured = Policy::STANDARD
        .proxy_at(&url("https://proxy.example"))
        .unwrap();
    assert_eq!(secured.port(), 443);
}

#[test]
fn a_user_in_the_clear_is_refused_unless_the_policy_sends_it() {
    let standard = refused(&Policy::STANDARD, "http://user:secret@proxy.example:3128");
    assert_eq!(standard.reason(), ProxyFault::InTheClear);
    let clear = Policy::STANDARD.proxy_credentials_in_the_clear();
    let at = clear
        .proxy_at(&url("http://user:secret@proxy.example:3128"))
        .unwrap();
    assert_eq!(
        at.authorization().map(|told| told.expose().to_string()),
        Some("Basic dXNlcjpzZWNyZXQ=".to_owned())
    );
    assert!(!format!("{at:?}").contains("dXNlcjpzZWNyZXQ="));
}

#[test]
fn each_fault_is_named_and_said() {
    let policy = Policy::STANDARD.proxy_credentials_in_the_clear();
    let cases = [
        (
            "http://proxy example",
            ProxyFault::Unreadable,
            "unreadable",
            "its URL cannot be read",
        ),
        (
            "socks5://proxy.example",
            ProxyFault::Scheme,
            "scheme",
            "a tunnel is asked of an http or https proxy alone",
        ),
        (
            "https://us%3Aer:pw@proxy.example",
            ProxyFault::User,
            "user",
            "its user cannot be sent",
        ),
    ];
    for (text, fault, name, said) in cases {
        let refused = refused(&policy, text);
        assert_eq!(refused.reason(), fault, "{text}");
        assert_eq!(fault.name(), name);
        assert_eq!(refused.to_string(), said);
        assert_eq!(refused.kind(), "not_a_proxy");
        assert_eq!(
            lunarlight_said::Says::said(&refused).id(),
            format!("egress.proxy.{name}")
        );
        assert_eq!(
            lunarlight_said::Says::said(&fault).id(),
            format!("egress.proxy.{name}")
        );
    }
    assert_eq!(ProxyFault::InTheClear.name(), "in_the_clear");
    assert_eq!(
        lunarlight_said::Says::said(&ProxyFault::InTheClear).json(),
        r#"{"id":"egress.proxy.in_the_clear","arguments":{}}"#
    );
    assert_eq!(
        ProxyFault::InTheClear.to_string(),
        "its user would be sent in the clear, so it is reached over https or told no user"
    );
}
