use lunarlight_encoding::encode_base64;
use lunarlight_said::Says as _;

use super::*;
use crate::{Tunnel, TunnelError, Tunnels};

fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

fn login(user: &str, password: &str) -> Login {
    Login::new(secret(user), secret(password)).unwrap()
}

/// `pair` as a client sends it in HTTP Basic, whatever it holds.
fn basic(pair: &[u8]) -> String {
    format!("Basic {}", encode_base64(pair))
}

/// What HTTPS's tunnels for `logins` make of a request with each of
/// `credentials` in a `Proxy-Authorization` of its own.
fn read(logins: Vec<Login>, credentials: &[&str]) -> Result<Option<Tunnel>, TunnelError> {
    let sent: String = credentials
        .iter()
        .map(|value| format!("Proxy-Authorization: {value}\r\n"))
        .collect::<Vec<_>>()
        .concat();
    let head = format!("CONNECT api.out-there:443 HTTP/1.0\r\nX-Note: kept\r\n{sent}\r\n");
    Tunnels::https(Admits::Logins(logins)).read(head.as_bytes())
}

/// Whether `credentials` let a client in where `mail` and `Zoë` are known.
fn let_in(credentials: &[&str]) -> bool {
    let logins = vec![login("mail", "hunter:2"), login("Zoë", "wachtwoord €")];
    match read(logins, credentials) {
        Ok(Some(_)) => true,
        Err(TunnelError::Login) => false,
        other => panic!("{other:?}"),
    }
}

#[test]
fn whoever_sends_one_of_the_logins_is_let_in() {
    for pair in ["mail:hunter:2", "Zoë:wachtwoord €"] {
        let sent = basic(pair.as_bytes());
        assert!(let_in(&[&sent]), "{pair}");
        let (_, token) = sent.split_once(' ').unwrap();
        assert!(let_in(&[&format!("bAsIc  {token}")]), "{pair}");
    }
    // What the kit's own clients send is what is read here.
    let sent = Authorization::basic_header("Zoë", &secret("wachtwoord €")).unwrap();
    assert!(let_in(&[&sent.expose()]));
}

#[test]
fn whoever_sends_another_login_is_not() {
    for pair in [
        "mail:hunter:3",
        "mail:hunter:",
        "mail:hunter:22",
        "mail:hunter:2hunter:2",
        "mail:HUNTER:2",
        "Mail:hunter:2",
        "mai:hunter:2",
        "mailmail:hunter:2",
        // A user of one login with the password of the other.
        "mail:wachtwoord €",
        "Zoë:hunter:2",
        // The same name with its diaeresis apart, and none at all.
        "Zoe\u{308}:wachtwoord €",
        "Zoe:wachtwoord €",
        ":hunter:2",
        "mail:",
        ":",
        "",
        "mail",
        "mailhunter2",
    ] {
        assert!(!let_in(&[&basic(pair.as_bytes())]), "{pair}");
    }
}

#[test]
fn what_is_no_credential_of_basic_is_no_login() {
    let (_, token) = basic(b"mail:hunter:2")
        .split_once(' ')
        .map(|(scheme, token)| (scheme.to_owned(), token.to_owned()))
        .unwrap();
    assert!(token.ends_with('='), "its padding is left out below");
    for value in [
        String::new(),
        "Basic".to_owned(),
        "Basic ".to_owned(),
        token.clone(),
        format!("Bearer {token}"),
        format!("Digest {token}"),
        format!("Basic{token}"),
        format!("Basic {}", token.trim_end_matches('=')),
        format!("Basic {token}="),
        format!("Basic {token} {token}"),
        format!("Basic {token}, Basic {token}"),
        format!("Basic token={token}"),
        "Basic mail:hunter:2".to_owned(),
        "Basic héhé".to_owned(),
        "Basic !!!!".to_owned(),
        // Its bytes are Latin-1's, which are no UTF-8.
        basic(b"Zo\xeb:wachtwoord"),
    ] {
        assert!(!let_in(&[&value]), "{value:?}");
    }
}

#[test]
fn a_client_that_sends_no_credential_or_two_is_not_let_in() {
    let right = basic(b"mail:hunter:2");
    assert!(!let_in(&[]));
    assert!(!let_in(&[&right, &right]), "which is meant cannot be told");
    assert!(!let_in(&[&right, "Basic"]));
    assert!(!let_in(&["Basic", &right]));
}

#[test]
fn an_origin_s_credential_is_no_login() {
    let head = format!(
        "CONNECT api.out-there:443 HTTP/1.0\r\nAuthorization: {}\r\n\r\n",
        basic(b"mail:hunter2")
    );
    let tunnels = Tunnels::https(Admits::Logins(vec![login("mail", "hunter2")]));
    assert_eq!(tunnels.read(head.as_bytes()), Err(TunnelError::Login));
}

#[test]
fn a_list_of_no_login_lets_nobody_in() {
    assert_eq!(read(Vec::new(), &[]), Err(TunnelError::Login));
    for pair in [":", "mail:hunter2"] {
        let sent = basic(pair.as_bytes());
        assert_eq!(
            read(Vec::new(), &[&sent]),
            Err(TunnelError::Login),
            "{pair}"
        );
    }
}

#[test]
fn a_login_in_the_list_twice_and_a_user_with_two_passwords_are_let_in() {
    let twice = || {
        vec![
            login("mail", "old"),
            login("mail", "new"),
            login("mail", "old"),
        ]
    };
    for pair in ["mail:old", "mail:new"] {
        assert!(read(twice(), &[&basic(pair.as_bytes())]).is_ok(), "{pair}");
    }
}

#[test]
fn the_credential_a_login_was_read_from_goes_no_further() {
    let sent = basic(b"mail:hunter2");
    let tunnel = read(vec![login("mail", "hunter2")], &[&sent])
        .unwrap()
        .unwrap();
    let names: Vec<&str> = tunnel
        .headers()
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["X-Note"]);
    // Where nobody is asked, it is the caller's to read.
    let head = format!("CONNECT api.out-there:443 HTTP/1.0\r\nProxy-Authorization: {sent}\r\n\r\n");
    let anyone = Tunnels::https(Admits::Anyone).read(head.as_bytes());
    let anyone = anyone.unwrap().unwrap();
    let credential = anyone.headers().get("proxy-authorization").unwrap();
    assert_eq!(credential.expose().as_str(), sent);
}

#[test]
fn what_no_client_could_send_and_what_was_left_empty_is_no_login() {
    for (user, password, refused, kind, said) in [
        (
            "",
            "s3cret",
            LoginError::NoUser,
            "no_user",
            "its user is empty",
        ),
        ("", "", LoginError::NoUser, "no_user", "its user is empty"),
        (
            "mail",
            "",
            LoginError::NoPassword,
            "no_password",
            "its password is empty",
        ),
        (
            "ma:il",
            "s3cret",
            LoginError::Colon,
            "colon",
            "its user holds a colon, which ends a user",
        ),
        (
            "ma\til",
            "s3cret",
            LoginError::Control,
            "control",
            "its user or its password holds a control character",
        ),
        (
            "mail",
            "s3cret\n",
            LoginError::Control,
            "control",
            "its user or its password holds a control character",
        ),
    ] {
        let why = Login::new(secret(user), secret(password)).unwrap_err();
        assert_eq!(why, refused, "{user:?}");
        assert_eq!(why.kind(), kind);
        assert_eq!(why.to_string(), said);
        assert_eq!(why.said().id(), format!("egress.login.{kind}"));
    }
}

#[test]
fn no_debug_shows_a_login() {
    let named = Secret::named("PROXY_PASSWORD", "hunter2");
    let admits = Admits::Logins(vec![Login::new(secret("mail"), named).unwrap()]);
    let shown = format!("{:?}", Tunnels::https(admits));
    assert!(shown.contains("[REDACTED:PROXY_PASSWORD]"), "{shown}");
    assert!(
        !shown.contains("mail") && !shown.contains("hunter2"),
        "{shown}"
    );
}
