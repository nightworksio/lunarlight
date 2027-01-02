//! What the tests of every module build from: a transport that keeps what
//! it is handed, the clock and the random bytes a mailer is given, and a
//! future run to its answer.

use std::fmt::Debug;
use std::future::{Future, ready};
use std::sync::Mutex;

use lunarlight_http::{Headers, Response};
use lunarlight_mail::vendors;
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeRandom, StoppedClock, answered, sendable};

use crate::error::{MailError, MailErrorKind};
use crate::mailer::Mailer;
use crate::transport::{Carried, Outgoing, Transport};
use crate::{Api, Mail, Mailbox};

/// Whom the tests' mail is from.
pub(crate) const FROM: &str = "Notes <hello@notes.example>";

/// The domain the tests' messages are known at.
pub(crate) const DOMAIN: &str = "notes.example";

/// The address the tests' mail goes to.
pub(crate) const ADA: &str = "ada@example.test";

/// The instant the tests' clock stands at.
pub(crate) const NOW: &str = "2026-12-14T09:00:00Z";

/// The id of the one message a mailer of [`mailer`] sends.
pub(crate) const ID: &str = "abababababababababababababababab@notes.example";

/// A [`Transport`] that sends nothing, keeps every message it is handed
/// in their order, and answers each as the test says.
pub(crate) struct Kept {
    held: Mutex<Vec<Outgoing>>,
    answer: Result<Carried, MailError>,
}

impl Kept {
    /// A transport that takes every message.
    pub(crate) fn taking() -> Self {
        Self::answering(Ok(Carried::new("kept")))
    }

    /// A transport that answers every message with `answer`.
    pub(crate) fn answering(answer: Result<Carried, MailError>) -> Self {
        Self {
            held: Mutex::default(),
            answer,
        }
    }

    /// Each message it was handed, as it is written, the first first.
    pub(crate) fn written(&self) -> Vec<String> {
        let held = self.held.lock().unwrap();
        held.iter()
            .map(|outgoing| outgoing.written().text().to_owned())
            .collect()
    }
}

impl Transport for Kept {
    fn carry(&self, outgoing: Outgoing) -> impl Future<Output = Result<Carried, MailError>> + Send {
        self.held.lock().unwrap().push(outgoing);
        ready(self.answer.clone())
    }
}

/// The clock every test's mailer reads, standing at [`NOW`].
pub(crate) fn clock() -> StoppedClock {
    StoppedClock::at(NOW.parse().unwrap())
}

/// A mailer of [`FROM`] at [`DOMAIN`] over `transport`, with the random
/// bytes of one message's id, [`ID`].
pub(crate) fn mailer<T>(transport: T) -> Mailer<T, StoppedClock, FakeRandom> {
    let from = Mailbox::parse(FROM).unwrap();
    Mailer::new(from, DOMAIN, transport, clock(), FakeRandom::of([0xab; 16])).unwrap()
}

/// A mail to [`ADA`], of a few words.
pub(crate) fn mail() -> Mail {
    Mail::new(ADA, "Your export is ready", "It waits for you.").unwrap()
}

/// The message [`mail`] is written as by a mailer of [`mailer`].
pub(crate) const WRITTEN: &str = "Date: Mon, 14 Dec 2026 09:00:00 +0000\r\n\
     From: \"Notes\" <hello@notes.example>\r\n\
     To: <ada@example.test>\r\n\
     Subject: Your export is ready\r\n\
     Message-ID: <abababababababababababababababab@notes.example>\r\n\
     MIME-Version: 1.0\r\n\
     Content-Type: text/plain; charset=utf-8\r\n\
     Content-Transfer-Encoding: quoted-printable\r\n\
     \r\n\
     It waits for you.\r\n";

/// What `future` answers, which every port here answers at once; it must
/// be one a host may move to another thread.
pub(crate) fn run<F: Future + Send>(future: F) -> F::Output {
    answered(sendable(future)).unwrap()
}

/// The key the tests' provider is asked with.
pub(crate) fn key() -> Secret<String> {
    Secret::named("POSTMARK_TOKEN", "server-token".to_owned())
}

/// An answer of `status` whose body is the JSON `body`, asking for the
/// wait `after` where it names one.
pub(crate) fn answer(status: u16, body: &str, after: Option<&str>) -> Response {
    let mut headers = vec![("Content-Type", "application/json")];
    headers.extend(after.map(|after| ("Retry-After", after)));
    Response::new(status, Headers::received(headers), body)
}

/// Why Postmark did not take a mail it answered with `status`, asking
/// for the wait `after` where it names one.
pub(crate) fn refusal(status: u16, after: Option<&str>) -> vendors::Error {
    let api = Api::postmark(key()).unwrap();
    api.read(&answer(status, "{}", after)).unwrap_err()
}

/// Why `lunarlight-mail` refused the mail that `refused` came of.
pub(crate) fn reason<T: Debug>(refused: Result<T, MailError>) -> lunarlight_mail::Kind {
    let error = refused.unwrap_err();
    assert_eq!(error.reason(), MailErrorKind::BadMail);
    error.engine().unwrap().reason()
}
