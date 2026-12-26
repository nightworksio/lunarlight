//! What a mail leaves through, keeping each and sending none.

use lunarlight_mailer::{Carried, MailError, Outgoing, Transport};

use crate::awaited::awaited;
use crate::held::Held;

/// A [`Transport`] that sends nothing: it keeps each message it is handed,
/// in order, for the test to read, says that `fake` took it, and can be
/// told to fail.
#[derive(Debug, Default)]
pub struct FakeTransport {
    held: Held<Carrying>,
}

#[derive(Default)]
struct Carrying {
    sent: Vec<Outgoing>,
    fails: Option<MailError>,
}

impl FakeTransport {
    /// Fails the next message with `error`, and keeps nothing of it.
    pub fn fail_next(&self, error: MailError) {
        self.held.lock().fails = Some(error);
    }

    /// Every message it was handed and took, in order.
    #[must_use]
    pub fn sent(&self) -> Vec<Outgoing> {
        self.held.lock().sent.clone()
    }

    fn carry_now(&self, outgoing: Outgoing) -> Result<Carried, MailError> {
        let mut held = self.held.lock();
        match held.fails.take() {
            Some(error) => Err(error),
            None => {
                held.sent.push(outgoing);
                Ok(Carried::new("fake"))
            }
        }
    }
}

impl Transport for FakeTransport {
    async fn carry(&self, outgoing: Outgoing) -> Result<Carried, MailError> {
        awaited(|| self.carry_now(outgoing)).await
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_mailer::{Mail, Mailbox, Mailer};

    use super::*;
    use crate::testing::finished;
    use crate::{FakeClock, FakeRandom};

    fn mailer() -> Mailer<FakeTransport, FakeClock, FakeRandom> {
        let from = Mailbox::parse("hello@notes.example").unwrap();
        let (clock, random) = (FakeClock::default(), FakeRandom::seeded(7));
        let transport = FakeTransport::default();
        Mailer::new(from, "notes.example", transport, clock, random).unwrap()
    }

    fn mail(subject: &str) -> Mail {
        Mail::new("ada@example.test", subject, "It waits for you.").unwrap()
    }

    /// The subject of every message `mailer`'s transport took.
    fn subjects(mailer: &Mailer<FakeTransport, FakeClock, FakeRandom>) -> Vec<String> {
        let sent = mailer.transport().sent();
        sent.iter()
            .filter_map(|outgoing| {
                let mut lines = outgoing.written().text().lines();
                lines.find_map(|line| line.strip_prefix("Subject: ").map(str::to_owned))
            })
            .collect()
    }

    #[test]
    fn each_message_is_taken_and_kept_in_order() {
        let mailer = mailer();
        for subject in ["one", "two"] {
            let carried = finished(mailer.send(mail(subject))).unwrap();
            assert_eq!((carried.by(), carried.id()), ("fake", None));
        }
        assert_eq!(subjects(&mailer), ["one", "two"]);
        assert_eq!(
            format!("{:?}", mailer.transport()),
            "FakeTransport { held: .. }"
        );
    }

    #[test]
    fn a_message_told_to_fail_is_not_kept_and_the_next_is_taken() {
        let (mailer, away) = (mailer(), MailError::undelivered(true));
        mailer.transport().fail_next(away.clone());
        assert_eq!(finished(mailer.send(mail("one"))), Err(away));
        assert!(finished(mailer.send(mail("two"))).is_ok());
        assert_eq!(subjects(&mailer), ["two"]);
    }
}
