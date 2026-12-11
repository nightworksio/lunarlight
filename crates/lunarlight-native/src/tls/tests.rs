use std::net::Ipv4Addr;

use rustls::crypto::aws_lc_rs::default_provider;
use rustls::pki_types::PrivatePkcs8KeyDer;
use rustls::sign::{CertifiedKey, SingleCertAndKey};
use rustls::version::{TLS12, TLS13};
use rustls::{ServerConfig, SupportedProtocolVersion};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::{TlsAcceptor, TlsConnector};

use super::*;

/// `der` in PEM, as a certificate.
fn pem(der: &[u8]) -> String {
    pem_as("CERTIFICATE", der)
}

/// `der` in PEM, under `label`.
fn pem_as(label: &str, der: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = format!("-----BEGIN {label}-----\n");
    for group in der.chunks(3) {
        let byte = |at: usize| u32::from(group.get(at).copied().unwrap_or(0));
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for (at, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            let digit = DIGITS[(bits >> shift & 63) as usize];
            text.push(if at > group.len() {
                '='
            } else {
                char::from(digit)
            });
        }
    }
    text + &format!("\n-----END {label}-----\n")
}

/// A certificate for `name` and its key, made for one test.
struct Made {
    der: CertificateDer<'static>,
    key: Vec<u8>,
}

fn made(name: &str) -> Made {
    let made = rcgen::generate_simple_self_signed([name.to_owned()]).unwrap();
    Made {
        der: made.cert.der().clone(),
        key: made.signing_key.serialize_der(),
    }
}

/// The port of a server on this machine that presents the certificate of
/// `shown`, signs with the key of `signing` and speaks `version`, and ends
/// each connection once its handshake is over.
async fn serving(shown: &Made, signing: &Made, version: &'static SupportedProtocolVersion) -> u16 {
    let provider = default_provider();
    let key = PrivatePkcs8KeyDer::from(signing.key.clone()).into();
    let key = provider.key_provider.load_private_key(key).unwrap();
    let presented = CertifiedKey::new(vec![shown.der.clone()], key);
    let config = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[version])
        .unwrap()
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(SingleCertAndKey::from(presented)));
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let _ = acceptor.accept(stream).await;
        }
    });
    port
}

/// Whether TLS made as `accepting` says agrees with the server on `port`,
/// which it takes for `service.example`.
async fn agreed(accepting: &Accepting<'_>, port: u16) -> bool {
    let connector = TlsConnector::from(Arc::new(client(accepting).unwrap()));
    let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .await
        .unwrap();
    let name = ServerName::try_from("service.example").unwrap();
    connector.connect(name, stream).await.is_ok()
}

fn pinning(pins: &[[u8; PIN]]) -> Accepting<'static> {
    Accepting {
        pins: Some(pins.to_vec()),
        ..Accepting::PUBLIC
    }
}

fn trusting(pem: &str) -> Accepting<'_> {
    let roots = Roots {
        origin: "ca.pem",
        pem,
    };
    Accepting {
        roots: Some(roots),
        ..Accepting::PUBLIC
    }
}

#[test]
fn a_pin_is_the_sha256_of_the_whole_certificate() {
    let sha256 = [
        0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22,
        0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00,
        0x15, 0xad,
    ];
    assert_eq!(pin(b"abc"), sha256);
}

#[tokio::test]
async fn a_pinned_certificate_is_accepted_and_any_other_is_refused() {
    let service = made("service.example");
    let other = [0; PIN];
    for version in [&TLS12, &TLS13] {
        let port = serving(&service, &service, version).await;
        assert!(agreed(&pinning(&[other, pin(&service.der)]), port).await);
        assert!(!agreed(&pinning(&[other]), port).await);
        assert!(!agreed(&pinning(&[]), port).await, "no pin accepts nothing");
        assert!(
            !agreed(&Accepting::PUBLIC, port).await,
            "no authority signed it"
        );
    }
}

/// A certificate is public. Whoever presents a pinned one without its key is
/// not who it names.
#[tokio::test]
async fn a_pinned_certificate_shown_without_its_key_is_refused() {
    let (service, thief) = (made("service.example"), made("service.example"));
    for version in [&TLS12, &TLS13] {
        let port = serving(&service, &thief, version).await;
        assert!(!agreed(&pinning(&[pin(&service.der)]), port).await);
    }
}

/// A pin trusts no root, the ones beside the public ones among them.
#[tokio::test]
async fn roots_are_trusted_and_not_beside_a_pin() {
    let service = made("service.example");
    let port = serving(&service, &service, &TLS13).await;
    let roots = pem(&service.der);
    assert!(agreed(&trusting(&roots), port).await);
    let pinned = Accepting {
        pins: Some(vec![[0; PIN]]),
        ..trusting(&roots)
    };
    assert!(!agreed(&pinned, port).await);
}

#[test]
fn roots_are_trusted_beside_the_public_ones_or_said_to_be_unreadable() {
    let count = |accepting: &Accepting<'_>| trusted(accepting.roots).map(|roots| roots.len());
    let public = count(&Accepting::PUBLIC).unwrap();
    let roots = pem(&made("ca.example").der);
    assert_eq!(count(&trusting(&roots)), Ok(public + 1));
    let wrapped =
        |body| format!("-----BEGIN CERTIFICATE-----\n{body}\n-----END CERTIFICATE-----\n");
    for (unreadable, why) in [
        (wrapped("AAAA"), "invalid"),
        (wrapped("!!!!"), "base64"),
        (String::new(), "there is no certificate in them"),
    ] {
        let error = client(&trusting(&unreadable)).err();
        assert!(
            matches!(&error, Some(TlsError::Roots { origin, reason }) if origin == "ca.pem" && reason.contains(why)),
            "{unreadable:?}: {error:?}"
        );
    }
}

#[test]
fn tls_without_a_cipher_suite_is_not_set_up() {
    let provider = CryptoProvider {
        cipher_suites: Vec::new(),
        ..default_provider()
    };
    let error = made_with(provider);
    assert!(matches!(error, Some(TlsError::Unmade { .. })), "{error:?}");
}

fn made_with(provider: CryptoProvider) -> Option<TlsError> {
    super::made(&Accepting::PUBLIC, provider).err()
}

/// A certificate for `name` and its key, each in PEM.
fn identity_of(name: &str) -> (String, Secret<String>) {
    let made = made(name);
    let key = pem_as("PRIVATE KEY", &made.key);
    (pem(&made.der), Secret::new(key))
}

fn showing<'a>(chain: &'a str, key: &'a Secret<String>) -> Accepting<'a> {
    Accepting {
        identity: Some(Identity { chain, key }),
        ..Accepting::PUBLIC
    }
}

/// Whether TLS made as `accepting` says has a certificate to show.
fn shows(accepting: &Accepting<'_>) -> bool {
    let config = client(accepting).unwrap();
    config.client_auth_cert_resolver.has_certs()
}

#[test]
fn an_identity_is_shown_and_none_where_there_is_none() {
    let (chain, key) = identity_of("client.example");
    assert!(shows(&showing(&chain, &key)));
    assert!(!shows(&Accepting::PUBLIC));
    let pinned = Accepting {
        pins: Some(vec![[0; PIN]]),
        ..showing(&chain, &key)
    };
    assert!(shows(&pinned), "beside a pin as well");
}

#[test]
fn an_identity_that_cannot_be_read_makes_no_tls_and_never_quotes_its_key() {
    let (chain, key) = identity_of("client.example");
    let (_, other) = identity_of("other.example");
    let garbled = Secret::new(
        key.expose()
            .replace(|letter: char| letter.is_ascii_lowercase(), "!"),
    );
    let empty = Secret::new(String::new());
    for (given, key, why) in [
        ("", &key, "there is no certificate in its chain"),
        (chain.as_str(), &empty, "its key is no private key in PEM"),
        (chain.as_str(), &garbled, "its key is no private key in PEM"),
    ] {
        let error = client(&showing(given, key)).err();
        let reason = why.to_owned();
        assert_eq!(error, Some(TlsError::Identity { reason }));
    }
    let error = client(&showing(&chain, &other)).err();
    assert!(
        matches!(&error, Some(TlsError::Identity { .. })),
        "a key that is not the certificate's: {error:?}"
    );
}

#[test]
fn each_error_reads_as_a_sentence_and_names_its_kind() {
    let reason = "it is empty".to_owned();
    for (error, kind, said) in [
        (
            TlsError::Roots {
                origin: "ca.pem".to_owned(),
                reason: reason.clone(),
            },
            "roots",
            "the certificate authorities in ca.pem could not be read: it is empty",
        ),
        (
            TlsError::Identity {
                reason: reason.clone(),
            },
            "identity",
            "the client's certificate could not be read: it is empty",
        ),
        (
            TlsError::Unmade { reason },
            "unmade",
            "TLS could not be set up: it is empty",
        ),
    ] {
        assert_eq!(error.to_string(), said);
        assert_eq!(error.kind(), kind);
    }
}

#[cfg(feature = "policy")]
#[test]
fn a_policy_is_accepted_as_it_says() {
    use lunarlight_egress::{Identity as Shown, Pin, Policy, Roots as Trusted};
    let key = Secret::new("-----BEGIN PRIVATE KEY-----\n".to_owned());
    let policy = Policy {
        roots: Some(Trusted {
            origin: "ca.pem".to_owned(),
            pem: "-----BEGIN CERTIFICATE-----\n".to_owned(),
        }),
        pins: Some(vec![Pin::new([7; PIN])]),
        identity: Some(Shown::new("chain", key.clone())),
        ..Policy::STANDARD
    };
    let accepting = Accepting::of(&policy);
    assert_eq!(
        accepting.roots,
        Some(Roots {
            origin: "ca.pem",
            pem: "-----BEGIN CERTIFICATE-----\n"
        })
    );
    assert_eq!(accepting.pins, Some(vec![[7; PIN]]));
    assert_eq!(
        accepting.identity,
        Some(Identity {
            chain: "chain",
            key: &key
        })
    );
    assert_eq!(Accepting::of(&Policy::STANDARD), Accepting::PUBLIC);
    let proxy = Accepting::proxy_of(&policy);
    assert_eq!(proxy.roots, accepting.roots);
    assert_eq!((proxy.pins, proxy.identity), (None, None));
    assert_eq!(Accepting::proxy_of(&Policy::STANDARD), Accepting::PUBLIC);
}
