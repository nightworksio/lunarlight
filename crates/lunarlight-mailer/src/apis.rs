//! Mail handed to a provider's HTTP API, the next provider asked where
//! one refuses it or does not answer.

use std::fmt;

use lunarlight_http::Http;
use lunarlight_mail::vendors::{Api, Extras, InTurn, Next, Outcome, Provider};

use crate::error::{MailError, MailErrorKind};
use crate::transport::{Carried, Outgoing, Transport};

/// A list of providers' APIs over the host's HTTP client: the transport
/// of a host that opens no connection of its own, a Worker among them.
///
/// A mail is handed to the first, and to the next where one refuses it
/// for a reason another may not share or leaves it unanswered, as
/// `lunarlight-mail` turns through them. Each `Api` holds its credential
/// as a secret, written into its own requests alone, and the client is
/// one of `lunarlight-egress`'s, which holds every request to the
/// application's policy.
///
/// Its `Debug` shows the providers by name, and neither a credential nor
/// the client.
pub struct Apis<H> {
    providers: Vec<Api>,
    once: bool,
    http: H,
}

impl<H> Apis<H> {
    /// A mail sent through `apis` in their order, each request through
    /// `http`.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::NoProvider`] where `apis` is empty, and
    /// [`MailErrorKind::Unsigned`] where one of them is Amazon SES's,
    /// whose requests its caller signs: an application sends through SES
    /// by its SMTP interface, or by a transport of its own that signs.
    pub fn new(apis: Vec<Api>, http: H) -> Result<Self, MailError> {
        if apis.is_empty() {
            return Err(MailError::new(MailErrorKind::NoProvider));
        }
        if apis.iter().any(|api| api.provider() == Provider::Ses) {
            return Err(MailError::new(MailErrorKind::Unsigned));
        }
        Ok(Self {
            providers: apis,
            once: false,
            http,
        })
    }

    /// A mail sent through `api` alone, which signs its own requests.
    pub(crate) fn one(api: Api, http: H) -> Self {
        Self {
            providers: vec![api],
            once: false,
            http,
        }
    }

    /// The same, asking no further provider once a request went
    /// unanswered after its connection was made: the mail then arrives at
    /// most once, where otherwise it may arrive twice, and it may not
    /// arrive at all.
    #[must_use]
    pub fn at_most_once(self) -> Self {
        Self { once: true, ..self }
    }
}

impl<H> fmt::Debug for Apis<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let named: Vec<&str> = self
            .providers
            .iter()
            .map(|api| api.provider().name())
            .collect();
        f.debug_struct("Apis")
            .field("providers", &named)
            .field("once", &self.once)
            .finish_non_exhaustive()
    }
}

impl<H: Http> Apis<H> {
    /// What came of handing `outgoing` to each provider in turn.
    async fn turned(&self, outgoing: Outgoing) -> Outcome {
        let (message, extras) = (outgoing.into_message(), Extras::new());
        let turn = InTurn::new(&self.providers, &message, &extras);
        let turn = if self.once { turn.at_most_once() } else { turn };
        let mut next = turn.first();
        // Each provider is asked once at most, so the turn ends.
        loop {
            next = match next {
                Next::Send(request, waiting) => match self.http.send(request).await {
                    Ok(response) => waiting.answered(&response),
                    Err(error) => waiting.unanswered(error),
                },
                Next::Done(outcome) => return outcome,
            };
        }
    }
}

impl<H: Http> Transport for Apis<H> {
    async fn carry(&self, outgoing: Outgoing) -> Result<Carried, MailError> {
        let outcome = self.turned(outgoing).await;
        let Some(sent) = outcome.sent() else {
            return Err(MailError::refused(outcome.refusals().to_vec()));
        };
        let carried = Carried::new(sent.provider().name());
        Ok(match sent.id() {
            Some(id) => carried.identified(id),
            None => carried,
        })
    }
}

#[cfg(test)]
mod tests;
