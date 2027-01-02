//! `lunarlight_egress::Tunnels::read` reads any bytes as a request for a
//! tunnel without stopping the process, and `Egress::tunnelling` judges
//! every tunnel it reads.
//!
//! The input is what a proxy received. Where it is no whole head yet, it is
//! shorter than the most a head may be. Where it is a tunnel, its head ends
//! with an empty line within the bytes and within that most, the tunnel goes
//! to a port allowed, and the head alone, or with anything after it, reads
//! as the same tunnel. Where it is refused, the answer is its status, the
//! length of its sentence and the sentence, and nothing else. Every tunnel
//! read is judged without waiting: held to the one address every name stands
//! for here, or refused by the policy's own kind with the status that kind
//! is answered with, and refused as the host's own wherever its host is
//! written as the address the policy names so, in any spelling.
//!
//! Where a login is asked for, a tunnel is read only from a head that sent
//! it and that reads the same where nobody is asked, and holds no
//! `Proxy-Authorization`; a refusal for it says neither a port nor a host.

#![no_main]

use std::future::{Future, ready};
use std::net::{IpAddr, Ipv4Addr};

use libfuzzer_sys::fuzz_target;
use lunarlight_egress::{
    Admits, Egress, Login, Policy, Resolver, ResolverError, Tunnel, TunnelError, Tunnels,
};
use lunarlight_secret::Secret;

/// An address out on the internet, which every name stands for here.
const OUTSIDE: IpAddr = IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1));

/// Another address out on the internet, which the policy names as the
/// host's own.
const OWN: IpAddr = IpAddr::V4(Ipv4Addr::new(1, 0, 0, 1));

/// Answers every name with [`OUTSIDE`].
struct Outside;

impl Resolver for Outside {
    fn addresses(
        &self,
        _host: &str,
    ) -> impl Future<Output = Result<Vec<IpAddr>, ResolverError>> + Send {
        ready(Ok(vec![OUTSIDE]))
    }
}

/// Holds `refused`'s answer to what it says of itself.
fn answered(refused: &TunnelError) {
    let answer = String::from_utf8(refused.answer()).expect("an answer is text");
    let status = format!("HTTP/1.1 {} ", refused.status());
    assert!(answer.starts_with(&status), "{answer:?}");
    let said = refused.to_string();
    let length = format!("Content-Length: {}\r\n", said.len());
    assert!(answer.contains(&length), "{answer:?}");
    assert!(answer.ends_with(&format!("\r\n\r\n{said}")), "{answer:?}");
    assert_eq!(
        answer.contains("Allow: CONNECT\r\n"),
        refused.status() == 405
    );
    assert_eq!(
        answer.contains("Proxy-Authenticate: Basic "),
        refused.status() == 407
    );
}

/// The login that is asked for, and what HTTP Basic writes it as.
const LOGIN: (&str, &str) = ("user", "word");
const SENT: &str = "dXNlcjp3b3Jk";

/// Holds what is read of `data` where a login is asked for to what is read
/// where nobody is.
fn asked(data: &[u8]) {
    let secret = |text: &str| Secret::new(text.to_owned());
    let login = Login::new(secret(LOGIN.0), secret(LOGIN.1)).expect("a login");
    let known = Tunnels::https(Admits::Logins(vec![login])).read(data);
    let anyone = Tunnels::https(Admits::Anyone).read(data);
    let place = |tunnel: &Tunnel| (tunnel.dial().clone(), tunnel.head());
    match &known {
        Ok(Some(tunnel)) => {
            let sent = data.windows(SENT.len()).any(|part| part == SENT.as_bytes());
            assert!(sent, "let in without the login");
            assert!(tunnel.headers().get("proxy-authorization").is_none());
            let anyone = anyone.expect("a tunnel").expect("a whole head");
            assert_eq!(place(tunnel), place(&anyone));
        }
        Err(TunnelError::Login) => {
            // Whatever is wrong with what comes after it is not told.
            let early = |kind| ["head", "too_long", "version", "method"].contains(&kind);
            assert!(!anyone.is_err_and(|refused| early(refused.kind())));
            answered(&TunnelError::Login);
        }
        same => assert_eq!(*same, anyone),
    }
}

fuzz_target!(|data: &[u8]| {
    asked(data);
    let small = Tunnels::to([443, 8443], Admits::Anyone).within(64);
    for tunnels in [Tunnels::https(Admits::Anyone), small] {
        match tunnels.read(data) {
            Ok(None) => assert!(data.len() < tunnels.most(), "a head past the most waits"),
            Ok(Some(tunnel)) => {
                let head = data
                    .get(..tunnel.head())
                    .expect("the head is within the bytes");
                assert!(head.ends_with(b"\r\n\r\n"), "{head:?}");
                assert!(tunnel.head() <= tunnels.most());
                assert!(tunnels.ports().any(|port| port == tunnel.dial().port()));
                assert_eq!(tunnels.read(head), Ok(Some(tunnel.clone())));
                let longer = [data, b"\r\n\r\nmore"].concat();
                assert_eq!(tunnels.read(&longer), Ok(Some(tunnel.clone())));
                let written = tunnel.dial().address().map(|one| one.to_canonical());
                let egress = Egress::new((), Outside, Policy::STANDARD.own([OWN]));
                let std::task::Poll::Ready(judged) =
                    lunarlight_port::poll_once(egress.tunnelling(tunnel))
                else {
                    panic!("nothing here waits");
                };
                match judged {
                    Ok(judged) => {
                        let addresses = judged.dial().addresses.clone().unwrap_or_default();
                        let literal = judged.dial().address();
                        assert!(
                            addresses == [OUTSIDE] || literal.is_some_and(|one| addresses == [one]),
                            "{addresses:?}"
                        );
                        assert_ne!(written, Some(OWN), "the host's own address is refused");
                    }
                    Err(refused) => {
                        assert!(matches!(refused, TunnelError::Inward(_)), "{refused:?}");
                        if written == Some(OWN) {
                            assert_eq!(refused.kind(), "own", "{refused:?}");
                        }
                        assert!([400, 403].contains(&refused.status()), "{refused:?}");
                        answered(&refused);
                    }
                }
            }
            Err(refused) => {
                assert!(refused.status() >= 400, "{refused:?}");
                answered(&refused);
            }
        }
    }
});
