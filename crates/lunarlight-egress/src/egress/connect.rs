//! Connections held to the policy, as requests are.
//!
//! A connection to an address inside the network is the same risk as a
//! request to one: a mail server's host taken from a form is a way to scan
//! the network one port at a time. So a dial and a WebSocket's handshake
//! pass the checks a request passes, in the same order: the list of hosts
//! before anything is looked up, then the name, looked up once and refused
//! where any address it stands for is internal, and the addresses that
//! passed written onto the dial for the adapter to connect to and nothing
//! else. Every connection handed out writes no secret before it is
//! secured, unless what opened it allowed cleartext.

use lunarlight_http::{HttpError, Method, Request};
use lunarlight_secret::{Secret, SecretText, Segment};
use lunarlight_socket::{Dial, Dialer, DynStream, DynWebSocket, Guarded, Handshake, WebSockets};

use super::Egress;
use crate::outward::{self, Inward};
use crate::policy::{Outward, SpecialUse};
use crate::resolver::Resolver;

/// The schemes a WebSocket's URL is read with, each as the web scheme whose
/// host and port rules it shares.
const AS_WEB: &[(&str, &str)] = &[("ws", "http"), ("wss", "https")];

/// The same, back.
const AS_SOCKET: &[(&str, &str)] = &[("http", "ws"), ("https", "wss")];

impl<C, R: Resolver> Egress<C, R> {
    /// `dial`, as the policy lets it be made, or why it may not be: held to
    /// the addresses its host was checked against, where the policy checks
    /// names.
    ///
    /// Every dial passes here. It is public for an application that judges
    /// a place before it keeps it, as a mail server's host given in a form,
    /// by the rule the dial will be held to.
    ///
    /// # Errors
    ///
    /// Where the policy does not let it be made, as [`Inward`] says.
    pub async fn dialing(&self, mut dial: Dial) -> Result<Dial, Inward> {
        // Before anything is looked up: a host that is not listed is not
        // asked about.
        if let Some(hosts) = &self.policy.hosts {
            hosts.admit_host(dial.host())?;
        }
        let held = dial.addresses.take();
        let host = dial.host();
        dial.addresses = match self.policy.outward {
            // Where names go unchecked the host is judged as it is written,
            // and a dial held to addresses is judged by them.
            Outward::NamesUnchecked if held.is_none() => {
                outward::as_written(host)?;
                None
            }
            Outward::NamesUnchecked => {
                let special = SpecialUse::Refused;
                Some(outward::held_to(&self.resolver, host, held, special).await?)
            }
            Outward::Only => {
                let special = self.policy.special_use;
                Some(outward::held_to(&self.resolver, host, held, special).await?)
            }
            Outward::InternalAllowed => held,
        };
        Ok(dial)
    }
}

impl<D: Dialer, R: Resolver> Dialer for Egress<D, R> {
    async fn dial(&self, dial: Dial) -> Result<Box<dyn DynStream>, HttpError> {
        let place = dial.place();
        let dial = self
            .dialing(dial)
            .await
            .map_err(|why| HttpError::new(why.unanswered(), &place, why))?;
        let stream = self.client.dial(dial.clone()).await?;
        Ok(Box::new(Guarded::stream(stream, &dial)))
    }
}

impl<C, R: Resolver> Egress<C, R> {
    /// `handshake`, as the policy lets it be sent, or why it may not be:
    /// held to the addresses its host was checked against, where the policy
    /// checks names.
    ///
    /// Its URL is read as the web URL it shares a host and a port with, and
    /// judged as a request to that URL is, then spelled back. A socket that
    /// is not secured sends no secret in its handshake, unless the handshake
    /// allows cleartext. Every handshake passes here; it is public as
    /// [`dialing`](Self::dialing) is.
    ///
    /// # Errors
    ///
    /// Where the policy does not let it be sent, as [`Inward`] says.
    pub async fn opening(&self, handshake: Handshake) -> Result<Handshake, Inward> {
        let url = rescheme(&handshake.url, AS_WEB).ok_or(Inward::Nameless)?;
        let request = Request {
            addresses: handshake.addresses.clone(),
            ..Request::new(Method::Get, url)
        };
        let judged = self.judged(request).await?;
        // The policy spells a URL with a web scheme, so it reads back.
        let url = rescheme(&judged.url, AS_SOCKET).ok_or(Inward::Nameless)?;
        let handshake = Handshake {
            url,
            addresses: judged.addresses,
            ..handshake
        };
        if !handshake.secured() && !handshake.cleartext && handshake.holds_secret() {
            return Err(Inward::Cleartext);
        }
        Ok(handshake)
    }
}

impl<W: WebSockets, R: Resolver> WebSockets for Egress<W, R> {
    async fn open(&self, handshake: Handshake) -> Result<Box<dyn DynWebSocket>, HttpError> {
        let url = handshake.url.clone();
        let handshake = self
            .opening(handshake)
            .await
            .map_err(|why| HttpError::new(why.unanswered(), &url, why))?;
        let socket = self.client.open(handshake.clone()).await?;
        Ok(Box::new(Guarded::socket(socket, &handshake)))
    }
}

/// `url` with its scheme replaced as `schemes` pair them, any case of it
/// matched, or nothing where it has none of them.
///
/// The scheme is in the first part of the text. Where that part is a
/// secret, the part with its scheme replaced is one too, and its value is
/// written once, into the secret that holds it.
fn rescheme(url: &SecretText, schemes: &[(&str, &str)]) -> Option<SecretText> {
    let (first, rest) = url.segments().split_first()?;
    let replaced = |text: &str| {
        let (scheme, after) = text.split_once(':')?;
        let (_, to) = schemes
            .iter()
            .find(|(from, _)| scheme.eq_ignore_ascii_case(from))?;
        Some(format!("{to}:{after}"))
    };
    let mut rewritten = match first {
        Segment::Plain(text) => SecretText::plain(replaced(text)?),
        Segment::Secret(secret) => SecretText::secret(Secret::new(replaced(secret.expose())?)),
    };
    for segment in rest {
        rewritten = match segment {
            Segment::Plain(text) => rewritten.then(text.as_str()),
            Segment::Secret(secret) => rewritten.then_secret(secret.clone()),
        };
    }
    Some(rewritten)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scheme_is_replaced_in_any_case_and_the_secrets_stay_where_they_were() {
        let ticket =
            SecretText::plain("WSS://push.example/?ticket=").then_secret(Secret::new("t-1"));
        let web = rescheme(&ticket, AS_WEB).unwrap();
        assert_eq!(web.expose().as_str(), "https://push.example/?ticket=t-1");
        assert_eq!(web.redacted(), "https://push.example/?ticket=[REDACTED]");
        let back = rescheme(&web, AS_SOCKET).unwrap();
        assert_eq!(back.expose().as_str(), "wss://push.example/?ticket=t-1");
    }

    #[test]
    fn a_url_held_whole_as_a_secret_is_one_still() {
        let whole = SecretText::secret(Secret::new("ws://gateway.example/?t=1"));
        let web = rescheme(&whole, AS_WEB).unwrap();
        assert_eq!(web.expose().as_str(), "http://gateway.example/?t=1");
        assert!(matches!(web.segments(), [Segment::Secret(_)]));
    }

    #[test]
    fn a_url_of_another_scheme_or_none_is_not_rewritten() {
        for url in ["https://gateway.example/", "gateway.example", "", "wss"] {
            assert_eq!(rescheme(&SecretText::plain(url), AS_WEB), None, "{url}");
        }
        assert_eq!(rescheme(&SecretText::default(), AS_WEB), None);
    }
}
