//! The mailer an application builds once and sends every mail through.

use std::fmt;

use lunarlight_clock::Clock;
use lunarlight_encoding::encode_hex;
use lunarlight_mail::{Mailbox, Message, MessageId, Recipients};
use lunarlight_rand::Random;

use crate::error::{MailError, MailErrorKind};
use crate::mail::{MOST_MESSAGE_BYTES, Mail};
use crate::transport::{Carried, Outgoing, Transport};

/// The random bytes the left part of a message's id is drawn as: 128
/// bits, written in 32 characters of hexadecimal, so no two messages of
/// one domain share an id.
const ID_BYTES: usize = 16;

/// What an application sends its mail with: whom it is from, the domain
/// its messages' ids are written at, the transport it leaves through,
/// and the host's clock and random bytes.
///
/// It is built once, as the application starts, and held in its context.
/// Each mail is written by `lunarlight-mail`, dated by the clock and
/// known by an id drawn at random, and handed to the transport: an
/// [`Smtp`](crate::Smtp) server [over](crate::Smtp::over) the host's
/// dialer, or [`Apis`](crate::Apis) over its HTTP client.
///
/// Its `Debug` shows whom it sends as and its bounds, and none of its
/// ports.
pub struct Mailer<T, C, R> {
    from: Mailbox,
    reply_to: Option<Mailbox>,
    domain: String,
    most: usize,
    transport: T,
    clock: C,
    random: R,
}

/// Whether a message's id may be written at `domain`.
///
/// # Errors
///
/// [`MailErrorKind::BadDomain`] where it may not.
pub(crate) fn identifies(domain: &str) -> Result<(), MailError> {
    // An id of the length every one drawn here has, so that what passes now
    // passes for each message.
    let longest = "0".repeat(ID_BYTES.saturating_mul(2));
    MessageId::new(&longest, domain)
        .map(|_| ())
        .map_err(|refused| MailError::said(MailErrorKind::BadDomain, refused))
}

impl<T, C, R> fmt::Debug for Mailer<T, C, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mailer")
            .field("from", &self.from)
            .field("reply_to", &self.reply_to)
            .field("domain", &self.domain)
            .field("most", &self.most)
            .finish_non_exhaustive()
    }
}

impl<T, C, R> Mailer<T, C, R> {
    /// A mailer that sends as `from` through `transport`, each message's
    /// id written at `domain`, a domain the application owns, dated by
    /// `clock` and drawn from `random`. A message may be
    /// [`MOST_MESSAGE_BYTES`] as it is written.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::BadDomain`] where `domain` is no host name, as
    /// `lunarlight-mail` holds a message's id to one.
    pub fn new(
        from: Mailbox,
        domain: &str,
        transport: T,
        clock: C,
        random: R,
    ) -> Result<Self, MailError> {
        identifies(domain)?;
        Ok(Self::at(from, domain, transport, clock, random))
    }

    /// The mailer of [`new`](Self::new), whose `domain` was
    /// [held](identifies) to what one is already.
    pub(crate) fn at(from: Mailbox, domain: &str, transport: T, clock: C, random: R) -> Self {
        Self {
            from,
            reply_to: None,
            domain: domain.to_owned(),
            most: MOST_MESSAGE_BYTES,
            transport,
            clock,
            random,
        }
    }

    /// The same mailer, the replies to its mail going to `mailbox` unless
    /// a mail names its own.
    #[must_use]
    pub fn reply_to(self, mailbox: Mailbox) -> Self {
        Self {
            reply_to: Some(mailbox),
            ..self
        }
    }

    /// The same mailer, a message at most `bytes` as it is written. A
    /// provider's own bound holds beside it.
    #[must_use]
    pub fn most(self, bytes: usize) -> Self {
        Self {
            most: bytes,
            ..self
        }
    }

    /// The most bytes a message may be as it is written.
    #[must_use]
    pub const fn most_bytes(&self) -> usize {
        self.most
    }

    /// The transport it sends through, for a host that reads what its
    /// own transport holds.
    #[must_use]
    pub const fn transport(&self) -> &T {
        &self.transport
    }
}

impl<T: Transport, C: Clock, R: Random> Mailer<T, C, R> {
    /// `mail`, written and sent to each of its recipients.
    ///
    /// Nothing is handed to the transport unless the whole mail is one
    /// `lunarlight-mail` writes, within the mailer's bound.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::Unrandom`] where no id could be drawn;
    /// [`MailErrorKind::BadMail`] where the mail names more recipients
    /// than a message takes or one of them twice, or is longer than a
    /// message may be; and [`MailErrorKind::Undelivered`] where the
    /// transport did not send it, which says whether the same may pass
    /// later.
    pub async fn send(&self, mail: Mail) -> Result<Carried, MailError> {
        let outgoing = self.written(mail)?;
        self.transport.carry(outgoing).await
    }

    /// `mail` as a message of this mailer's, and as it is written.
    fn written(&self, mail: Mail) -> Result<Outgoing, MailError> {
        let refused = |refused| MailError::said(MailErrorKind::BadMail, refused);
        let mut drawn = [0_u8; ID_BYTES];
        self.random
            .fill(&mut drawn)
            .map_err(|_| MailError::new(MailErrorKind::Unrandom))?;
        let id = MessageId::new(&encode_hex(&drawn), &self.domain).map_err(refused)?;
        let recipients = Recipients::new(mail.to, Vec::new(), Vec::new()).map_err(refused)?;
        let message = Message::new(self.from.clone(), recipients, id, self.clock.now())
            .subject(&mail.subject)
            .text(&mail.text);
        let message = match &mail.html {
            Some(html) => message.html(html),
            None => message,
        };
        let message = match mail.reply_to.or_else(|| self.reply_to.clone()) {
            Some(mailbox) => message.reply_to(mailbox),
            None => message,
        };
        let written = message.written(self.most).map_err(refused)?;
        Ok(Outgoing::new(message, written))
    }
}

#[cfg(test)]
mod tests;
