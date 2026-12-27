//! The TLS a server speaks: the certificate it shows, which may be another
//! while it serves, and the one it asks its clients for.

use std::fmt;
use std::sync::{Arc, PoisonError, RwLock};

use rustls::crypto::CryptoProvider;
use rustls::crypto::aws_lc_rs::default_provider;
use rustls::server::danger::ClientCertVerifier;
use rustls::server::{
    ClientHello, NoServerSessionStorage, ResolvesServerCert, WebPkiClientVerifier,
};
use rustls::sign::CertifiedKey;
use rustls::{RootCertStore, ServerConfig};

use crate::tls::{Identity, Roots, TlsError, beside, shown};

/// Whether a server asks its clients for a certificate, and which authorities
/// it accepts one of.
///
/// They are the application's own and never the public ones beside them:
/// those sign for whoever owns a name, so a server that trusted them would let
/// in every one of their customers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clients<'a> {
    /// Every client shows one these signed, and one that does not is refused
    /// in the handshake.
    Needed(Roots<'a>),
    /// A client that shows one shows one these signed, and one that shows none
    /// is let in as well: the application decides what it may do.
    Asked(Roots<'a>),
}

/// The certificate a server shows, and its key: the ones it is made with,
/// until others are [put in their place](Self::show).
///
/// A handshake is made with the ones there are as it begins, and a connection
/// already made is left as it is.
pub struct Shown {
    provider: Arc<CryptoProvider>,
    current: RwLock<Arc<CertifiedKey>>,
}

impl Shown {
    /// `identity`, shown to whoever connects.
    ///
    /// # Errors
    ///
    /// [`TlsError::Certificate`] where the certificate or the key cannot be
    /// read, or the key is not the certificate's.
    pub fn new(identity: Identity<'_>) -> Result<Self, TlsError> {
        let provider = Arc::new(default_provider());
        let current = RwLock::new(certified(identity, &provider)?);
        Ok(Self { provider, current })
    }

    /// Shows `identity` from the next handshake on.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new); the one shown before then stays.
    pub fn show(&self, identity: Identity<'_>) -> Result<(), TlsError> {
        let certified = certified(identity, &self.provider)?;
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = certified;
        Ok(())
    }
}

/// Nothing of the certificate or its key.
impl fmt::Debug for Shown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shown").finish_non_exhaustive()
    }
}

impl ResolvesServerCert for Shown {
    fn resolve(&self, _: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        let current = self.current.read().unwrap_or_else(PoisonError::into_inner);
        Some(Arc::clone(&current))
    }
}

/// `identity`, its key held to its certificate.
fn certified(
    identity: Identity<'_>,
    provider: &CryptoProvider,
) -> Result<Arc<CertifiedKey>, TlsError> {
    let unread = |reason: String| TlsError::Certificate { reason };
    let (chain, key) = shown(identity, unread)?;
    CertifiedKey::from_der(chain, key, provider)
        .map(Arc::new)
        .map_err(|error| unread(error.to_string()))
}

/// The TLS of a server that shows `shown` and asks `clients` for theirs, in TLS
/// 1.2 and 1.3. It names no protocol spoken over it: a server that does adds
/// it to `alpn_protocols`.
///
/// Where clients are asked for a certificate no session is resumed: a resumed
/// one brings the certificate its client showed then, which nobody looks at
/// again, so a client would be let in after its certificate had ended.
///
/// # Errors
///
/// [`TlsError::Roots`] where the authorities of its clients cannot be read, and
/// [`TlsError::Unmade`] where rustls cannot be set up.
pub fn server(shown: Arc<Shown>, clients: Option<Clients<'_>>) -> Result<ServerConfig, TlsError> {
    let unmade = |reason: String| TlsError::Unmade { reason };
    let provider = Arc::clone(&shown.provider);
    let config = ServerConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()
        .map_err(|error| unmade(error.to_string()))?;
    let is_asked = clients.is_some();
    let config = match clients {
        None => config.with_no_client_auth(),
        Some(clients) => config.with_client_cert_verifier(asking(clients, provider)?),
    };
    let mut config = config.with_cert_resolver(shown);
    if is_asked {
        config.session_storage = Arc::new(NoServerSessionStorage {});
        config.send_tls13_tickets = 0;
    }
    Ok(config)
}

/// What judges the certificate a client shows, by the authorities `clients` name
/// and no other: a public one among them would let in whoever has a
/// certificate of its.
///
/// # Errors
///
/// As [`server`].
fn asking(
    clients: Clients<'_>,
    provider: Arc<CryptoProvider>,
) -> Result<Arc<dyn ClientCertVerifier>, TlsError> {
    let unmade = |reason: String| TlsError::Unmade { reason };
    let (Clients::Needed(roots) | Clients::Asked(roots)) = clients;
    let roots = Arc::new(beside(RootCertStore::empty(), roots)?);
    let verifier = WebPkiClientVerifier::builder_with_provider(roots, provider);
    let verifier = match clients {
        Clients::Needed(_) => verifier,
        Clients::Asked(_) => verifier.allow_unauthenticated(),
    };
    verifier.build().map_err(|error| unmade(error.to_string()))
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::Secret;
    use rustls::pki_types::ServerName;
    use tokio::io::duplex;
    use tokio_rustls::{TlsAcceptor, TlsConnector};

    use super::*;
    use crate::testing::{Made, made, pem, pem_as};
    use crate::{Accepting, PIN, client, pin};

    /// A certificate and its key in PEM.
    struct Written {
        pin: [u8; PIN],
        chain: String,
        key: Secret<String>,
    }

    impl Written {
        fn of(made: &Made) -> Self {
            Self {
                pin: pin(&made.der),
                chain: pem(&made.der),
                key: Secret::new(pem_as("PRIVATE KEY", &made.key)),
            }
        }

        fn identity(&self) -> Identity<'_> {
            Identity {
                chain: &self.chain,
                key: &self.key,
            }
        }

        fn roots(&self) -> Roots<'_> {
            Roots {
                origin: "clients.pem",
                pem: &self.chain,
            }
        }
    }

    /// Whether a client that accepts the certificate of `pin` alone and shows
    /// `identity` agrees with `config`, and the certificate the server then
    /// has of it.
    async fn agreed(
        config: &ServerConfig,
        pin: [u8; PIN],
        identity: Option<Identity<'_>>,
    ) -> Result<Option<[u8; PIN]>, ()> {
        let accepting = Accepting {
            pins: Some(vec![pin]),
            identity,
            ..Accepting::PUBLIC
        };
        let connector = TlsConnector::from(Arc::new(client(&accepting).unwrap()));
        let acceptor = TlsAcceptor::from(Arc::new(config.clone()));
        let (near, far) = duplex(65_536);
        let name = ServerName::try_from("service.example").unwrap();
        let connecting = connector.connect(name, near);
        let (connected, accepted) = tokio::join!(connecting, acceptor.accept(far));
        // A client in TLS 1.3 is done before the server judged its certificate.
        let (Ok(_), Ok(accepted)) = (connected, accepted) else {
            return Err(());
        };
        let shown = accepted.get_ref().1.peer_certificates();
        Ok(shown.and_then(<[_]>::first).map(|der| crate::pin(der)))
    }

    #[tokio::test]
    async fn another_certificate_is_shown_from_the_next_handshake_on() {
        let [first, second] = [(); 2].map(|()| Written::of(&made("service.example")));
        let shown = Arc::new(Shown::new(first.identity()).unwrap());
        let config = server(Arc::clone(&shown), None).unwrap();
        assert_eq!(agreed(&config, first.pin, None).await, Ok(None));
        assert_eq!(agreed(&config, second.pin, None).await, Err(()));
        shown.show(second.identity()).unwrap();
        assert_eq!(agreed(&config, second.pin, None).await, Ok(None));
        // A certificate whose key is another's leaves the one there is.
        let mixed = Identity {
            chain: &first.chain,
            key: &second.key,
        };
        assert_eq!(shown.show(mixed).unwrap_err().kind(), "certificate");
        assert_eq!(agreed(&config, second.pin, None).await, Ok(None));
    }

    #[tokio::test]
    async fn a_client_is_asked_for_a_certificate_its_own_authorities_signed() {
        let service = Written::of(&made("service.example"));
        let [known, stranger] = [(); 2].map(|()| Written::of(&made("client.example")));
        let shown = Arc::new(Shown::new(service.identity()).unwrap());
        let of = |clients| server(Arc::clone(&shown), clients).unwrap();
        let needed = of(Some(Clients::Needed(known.roots())));
        let asked = of(Some(Clients::Asked(known.roots())));
        let nobody = of(None);
        // What a client showed is looked at each time it connects.
        for (config, is_resumed) in [(&needed, false), (&asked, false), (&nobody, true)] {
            assert_eq!(config.session_storage.can_cache(), is_resumed);
            assert_eq!(config.send_tls13_tickets > 0, is_resumed);
        }
        for (config, shows, agrees) in [
            (&needed, Some(&known), Ok(Some(known.pin))),
            (&needed, Some(&stranger), Err(())),
            (&needed, None, Err(())),
            (&asked, Some(&known), Ok(Some(known.pin))),
            (&asked, Some(&stranger), Err(())),
            (&asked, None, Ok(None)),
            (&nobody, Some(&known), Ok(None)),
        ] {
            let identity = shows.map(Written::identity);
            assert_eq!(agreed(config, service.pin, identity).await, agrees);
        }
    }

    /// An authority named `name`, and a certificate it signed for a client.
    fn signing(name: &str) -> (Made, Written) {
        let key = || rcgen::KeyPair::generate().unwrap();
        let mut params = rcgen::CertificateParams::new(Vec::new()).unwrap();
        params.distinguished_name = rcgen::DistinguishedName::new();
        let common = rcgen::DnType::CommonName;
        params.distinguished_name.push(common, name);
        params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        let signs = rcgen::CertifiedIssuer::self_signed(params, key()).unwrap();
        let client = rcgen::CertificateParams::new(["client.example".to_owned()]).unwrap();
        let its = key();
        let client = client.signed_by(&its, &signs).unwrap();
        let authority = Made {
            der: signs.as_ref().der().clone(),
            key: Vec::new(),
        };
        let client = Made {
            der: client.der().clone(),
            key: its.serialize_der(),
        };
        (authority, Written::of(&client))
    }

    /// The bytes of each of `names`.
    fn subjects(names: &[rustls::DistinguishedName]) -> Vec<&[u8]> {
        names.iter().map(AsRef::<[u8]>::as_ref).collect()
    }

    #[test]
    fn a_client_s_certificate_is_judged_by_the_authorities_given_and_no_other() {
        let given = ["First of ours", "Second of ours"].map(|name| signing(name).0.der);
        let pem: String = given.iter().map(|der| pem(der)).collect();
        let roots = Roots {
            origin: "clients.pem",
            pem: &pem,
        };
        let mut ours = RootCertStore::empty();
        for der in given {
            ours.add(der).unwrap();
        }
        for clients in [Clients::Needed(roots), Clients::Asked(roots)] {
            let judge = asking(clients, Arc::new(default_provider())).unwrap();
            // The subject of each authority it trusts, which it tells a client.
            let trusted = subjects(judge.root_hint_subjects());
            assert_eq!(trusted.len(), 2);
            assert_eq!(trusted, subjects(&ours.subjects()));
        }
        assert_eq!(
            beside(RootCertStore::empty(), roots).unwrap().roots,
            ours.roots
        );
    }

    #[tokio::test]
    async fn a_certificate_another_authority_signed_lets_nobody_in() {
        let service = Written::of(&made("service.example"));
        let (ours, known) = signing("Ours");
        let (_, stranger) = signing("Theirs");
        let pem = pem(&ours.der);
        let roots = Roots {
            origin: "clients.pem",
            pem: &pem,
        };
        let shown = Arc::new(Shown::new(service.identity()).unwrap());
        for clients in [Clients::Needed(roots), Clients::Asked(roots)] {
            let config = server(Arc::clone(&shown), Some(clients)).unwrap();
            let let_in = agreed(&config, service.pin, Some(known.identity())).await;
            assert_eq!(let_in, Ok(Some(known.pin)));
            let refused = agreed(&config, service.pin, Some(stranger.identity())).await;
            assert_eq!(refused, Err(()), "{clients:?}");
        }
    }

    #[test]
    fn what_cannot_be_read_says_what_and_quotes_no_key() {
        let service = Written::of(&made("service.example"));
        let key = Secret::new("hunter2".to_owned());
        let keyless = Identity {
            chain: &service.chain,
            key: &key,
        };
        let error = Shown::new(keyless).unwrap_err();
        assert_eq!(
            error.to_string(),
            "the server's certificate could not be read: its key is no private key in PEM"
        );
        let shown = Arc::new(Shown::new(service.identity()).unwrap());
        assert_eq!(format!("{shown:?}"), "Shown { .. }");
        let empty = Roots {
            origin: "clients.pem",
            pem: "",
        };
        let refused = server(shown, Some(Clients::Needed(empty))).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "the certificate authorities in clients.pem could not be read: there is no certificate in them"
        );
    }
}
