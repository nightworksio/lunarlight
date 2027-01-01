use std::net::Ipv4Addr;

use lunarlight_said::Says as _;
use rustls::crypto::aws_lc_rs::default_provider;
use rustls::pki_types::PrivatePkcs8KeyDer;
use rustls::sign::{CertifiedKey, SingleCertAndKey};
use rustls::version::{TLS12, TLS13};
use rustls::{ServerConfig, SupportedProtocolVersion};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::{TlsAcceptor, TlsConnector};

use super::*;
use crate::testing::{Made, made, pem, pem_as};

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

/// A certificate for `service.example` that holds from the first second of
/// `from` to the first of `to`, each a year's first day.
fn dated(from: i32, to: i32) -> Made {
    let key = rcgen::KeyPair::generate().unwrap();
    let mut params = rcgen::CertificateParams::new(["service.example".to_owned()]).unwrap();
    params.not_before = rcgen::date_time_ymd(from, 1, 1);
    params.not_after = rcgen::date_time_ymd(to, 1, 1);
    Made {
        der: params.self_signed(&key).unwrap().der().clone(),
        key: key.serialize_der(),
    }
}

/// What the verifier of `pins` says of `shown` at `second`.
fn verified(pins: &[[u8; PIN]], shown: &[u8], second: u64) -> Result<(), rustls::Error> {
    let pinned = Pinned {
        pins: pins.to_vec(),
        provider: Arc::new(default_provider()),
    };
    let name = ServerName::try_from("service.example").unwrap();
    let now = UnixTime::since_unix_epoch(std::time::Duration::from_secs(second));
    let shown = CertificateDer::from(shown.to_vec());
    pinned
        .verify_server_cert(&shown, &[], &name, &[], now)
        .map(drop)
}

/// A pin left in place past its certificate's life is found at once.
#[tokio::test]
async fn a_pinned_certificate_past_its_end_is_refused() {
    let service = dated(2020, 2021);
    for version in [&TLS12, &TLS13] {
        let port = serving(&service, &service, version).await;
        assert!(!agreed(&pinning(&[pin(&service.der)]), port).await);
    }
}

/// Both of its dates are of the seconds it holds, and a moment no second
/// count holds is past its end.
#[test]
fn a_pinned_certificate_holds_from_its_first_second_to_its_last() {
    let service = dated(2020, 2030);
    let pins = [pin(&service.der)];
    let (first, last) = (1_577_836_800, 1_893_456_000);
    let refused = |error: CertificateError| -> Result<(), rustls::Error> { Err(error.into()) };
    let at = |second| verified(&pins, &service.der, second);
    assert_eq!(at(first - 1), refused(CertificateError::NotValidYet));
    assert_eq!(at(first), Ok(()));
    assert_eq!(at(last), Ok(()));
    assert_eq!(at(last + 1), refused(CertificateError::Expired));
    assert_eq!(at(u64::MAX), refused(CertificateError::Expired));
    let other = refused(CertificateError::ApplicationVerificationFailure);
    assert_eq!(verified(&[[0; PIN]], &service.der, first), other);
    assert_eq!(
        verified(&[pin(b"abc")], b"abc", first),
        refused(CertificateError::BadEncoding),
        "a pinned certificate whose dates cannot be read"
    );
}

/// The DER of a certificate of version 1 that holds through `times`, each
/// written whole, with its tag, and nothing else that would be checked.
fn validity_of(times: &[&[u8]]) -> Vec<u8> {
    let empty = der::write(Tag::SEQUENCE, &[]);
    let signed = der::write(
        Tag::SEQUENCE,
        &[
            &der::write(Tag::INTEGER, &[&[1]]),
            &empty,
            &empty,
            &der::write(Tag::SEQUENCE, times),
        ],
    );
    der::write(Tag::SEQUENCE, &[&signed])
}

fn utc(text: &str) -> Vec<u8> {
    der::write(Tag::UTC_TIME, &[text.as_bytes()])
}

fn generalized(text: &str) -> Vec<u8> {
    der::write(Tag::GENERALIZED_TIME, &[text.as_bytes()])
}

/// A year of two digits from 50 is of the 1900s, and below of the 2000s; one
/// of four is as written. Each is UTC, to the second.
#[test]
fn a_certificate_s_dates_are_read_as_rfc_5280_writes_them() {
    let read = |first: &[u8], last: &[u8]| dates(&validity_of(&[first, last]));
    assert_eq!(
        read(&utc("500101000000Z"), &utc("491231235959Z")),
        Some((-631_152_000, 2_524_607_999))
    );
    assert_eq!(
        read(
            &generalized("20500101000000Z"),
            &generalized("99991231235959Z")
        ),
        Some((2_524_608_000, 253_402_300_799))
    );
    assert_eq!(
        dates(&made("service.example").der),
        Some((157_766_400, 67_090_118_400))
    );
}

/// Only a validity of exactly two moments, each of whole seconds in UTC, is
/// read, and a moment that is no date of the calendar is none.
#[test]
fn dates_written_any_other_way_are_not_read() {
    let good = utc("500101000000Z");
    for unread in [
        "+50101000000Z",
        "5001010000Z",
        "5001010000000Z",
        "500101000000",
        "500101000000+0000",
        "501301000000Z",
        "500230000000Z",
        "500101240000Z",
    ] {
        assert_eq!(
            dates(&validity_of(&[&good, &utc(unread)])),
            None,
            "{unread}"
        );
    }
    for unread in ["2050010100000Z", "20500101000000.5Z", "+0500101000000Z"] {
        let unread = generalized(unread);
        assert_eq!(dates(&validity_of(&[&good, &unread])), None);
    }
    let octets = der::write(Tag::OCTET_STRING, &[b"500101000000Z"]);
    assert_eq!(dates(&validity_of(&[&good, &octets])), None);
    assert_eq!(dates(&validity_of(&[&good])), None);
    assert_eq!(dates(&validity_of(&[&good, &good, &good])), None);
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
            TlsError::Certificate {
                reason: reason.clone(),
            },
            "certificate",
            "the server's certificate could not be read: it is empty",
        ),
        (
            TlsError::Unmade { reason },
            "unmade",
            "TLS could not be set up: it is empty",
        ),
    ] {
        assert_eq!(error.to_string(), said);
        assert_eq!(error.kind(), kind);
        assert_eq!(error.said().id(), format!("native.tls.{kind}"));
        assert!(!error.said().json().contains("empty"), "{error}");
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

/// What webpki, as rustls asks it, says of the case `case` of
/// `vectors/crypto/x509/chain/`, whose key's certificate is for `name`.
fn webpki(case: &str, name: &str) -> Result<(), rustls::Error> {
    // Each list of the case holds texts in base64, which no JSON escapes.
    let ders = |member: &str| -> Vec<CertificateDer<'static>> {
        let (_, after) = case.split_once(&format!("\"{member}\": [")).unwrap();
        let (list, _) = after.split_once(']').unwrap();
        let written = list.split('"').skip(1).step_by(2);
        written
            .map(|der| CertificateDer::from(lunarlight_crypto::decode_base64(der).unwrap()))
            .collect()
    };
    let mut roots = RootCertStore::empty();
    for root in ders("roots") {
        roots.add(root).unwrap();
    }
    let provider = Arc::new(default_provider());
    let verifier =
        rustls::client::WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider)
            .build()
            .unwrap();
    let chain = ders("chain");
    let name = ServerName::try_from(name.to_owned()).unwrap();
    let now = UnixTime::since_unix_epoch(std::time::Duration::from_secs(1_800_000_000));
    verifier
        .verify_server_cert(&chain[0], &chain[1..], &name, &[], now)
        .map(drop)
}

/// The cases the kit's own check answers, asked of webpki: it holds an
/// authority of one's own to the names it permits, through an authority
/// below it too, and to its networks, a kind it is given none of excluded
/// whole. It keeps nothing of a root's path length or purposes, so the
/// cases that turn on those are taken here, as the authority's
/// documentation says.
#[test]
fn webpki_holds_an_authority_of_one_s_own_to_its_names_and_not_to_its_path() {
    macro_rules! case {
        ($name:literal) => {
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../vectors/crypto/x509/chain/own-authority-",
                $name,
                ".json"
            ))
        };
    }
    let (nas, bank) = ("nas.home.example", "bank.example");
    assert_eq!(webpki(case!("within-its-names"), nas), Ok(()));
    let below = case!("of-a-longer-path-with-an-authority-below");
    assert_eq!(webpki(below, nas), Ok(()));
    let (inside, six) = ("192.168.1.9", "2001:db8::1");
    for name in [nas, inside, six] {
        let each = case!("of-names-and-networks-each-within");
        assert_eq!(webpki(each, name), Ok(()), "{name}");
    }
    assert_eq!(webpki(case!("of-addresses-alone-within"), inside), Ok(()));
    let one = case!("of-one-address-that-one");
    assert_eq!(webpki(one, "192.0.2.1"), Ok(()));
    // A mailbox and a URI are no name a client connects to, and stay open.
    assert_eq!(webpki(case!("a-mailbox-below-names-alone"), nas), Ok(()));
    assert_eq!(webpki(case!("a-uri-below-names-alone"), nas), Ok(()));
    for (case, name) in [
        (case!("an-address-below-names-alone"), inside),
        (case!("an-ipv6-address-below-names-alone"), "fd00::9"),
        (case!("an-address-beside-a-name-within"), nas),
        (case!("of-networks-an-address-outside"), "192.168.2.9"),
        (case!("of-networks-an-ipv6-address-outside"), "2001:db8::2"),
        (case!("of-addresses-alone-a-name"), nas),
        (case!("of-addresses-alone-a-wildcard"), nas),
        (case!("of-addresses-alone-an-ipv6-address"), "fd00::9"),
        (case!("of-ipv6-alone-an-ipv4-address"), inside),
        (case!("of-one-address-the-next"), "192.0.2.2"),
        (
            case!("whose-addresses-an-authority-below-widens"),
            "8.8.8.8",
        ),
        (case!("outside-its-names"), bank),
        (case!("a-name-that-ends-alike"), "nothome.example"),
        (case!("one-name-within-and-one-outside"), nas),
        (case!("outside-its-names-through-an-authority-below"), bank),
        (case!("whose-names-an-authority-below-widens"), bank),
    ] {
        let refused = webpki(case, name).unwrap_err();
        // A certificate the root does not vouch for, and not another name's.
        let shown = format!("{refused:?}");
        assert!(shown.contains("NameConstraintViolation"), "{shown}");
    }
    assert_eq!(webpki(case!("with-an-authority-below"), nas), Ok(()));
    assert_eq!(webpki(case!("for-servers-alone-a-server"), nas), Ok(()));
}
