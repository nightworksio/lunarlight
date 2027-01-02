//! Where a connection may be made.

use lunarlight_bridge::{Failure as Failed, Step, Task, egress, secret};

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::egress::{
    Dial, Dialing, DialingLookup, Failure, Guest, GuestDialingLookup, GuestOpeningLookup,
    GuestPolicy, Handshake, Opened, Opening, OpeningLookup, Policy, Refusal, Rules,
};
use crate::bindings::exports::nightworksio::lunarlight::secret::SecretBorrow;
use crate::crossing::{Answer, Request, answered, answered_with, ported, quiet};

refused!(Failure, Refusal);

/// The name `task` asks the addresses of.
///
/// # Errors
///
/// As [`answered`], where the question names no host: one that cannot be
/// read ends the call as a fault of the component's.
fn asked(task: &Task<String>) -> Result<String, Failed> {
    Answer::of(task.question())?.field("host")
}

/// A dial being judged, and the name it asks the addresses of, read when it
/// is asked.
pub struct Dialed {
    task: Task<String>,
    host: String,
}

/// What `step` of judging a dial comes to.
fn dialing(step: Step<String>) -> Dialing {
    match step {
        Step::Done(done) => {
            Dialing::Done(done.and_then(|done| answered(&done)).map_err(Failure::from))
        }
        Step::Asks(task) => match asked(&task) {
            Ok(host) => Dialing::Asks(DialingLookup::new(Dialed { task, host })),
            Err(failure) => Dialing::Done(Err(failure.into())),
        },
    }
}

impl GuestDialingLookup for Dialed {
    fn host(&self) -> String {
        self.host.clone()
    }

    fn answer(lookup: DialingLookup, addresses: Result<Vec<String>, String>) -> Dialing {
        dialing(lookup.into_inner::<Self>().task.answer(&ported(addresses)))
    }
}

/// A handshake being judged, the name it asks the addresses of, read when
/// it is asked, and the secrets it was handed with, which its URL is
/// answered with.
pub struct Greeted {
    task: Task<String>,
    host: String,
    handed: Vec<secret::Secret>,
}

/// What `step` of judging a handshake comes to.
fn opening(step: Step<String>, handed: Vec<secret::Secret>) -> Opening {
    match step {
        Step::Done(done) => {
            let opened: Result<Opened, Failed> =
                done.and_then(|done| answered_with(&done, &handed));
            Opening::Done(opened.map_err(Failure::from))
        }
        Step::Asks(task) => match asked(&task) {
            Ok(host) => Opening::Asks(OpeningLookup::new(Greeted { task, host, handed })),
            Err(failure) => Opening::Done(Err(failure.into())),
        },
    }
}

impl GuestOpeningLookup for Greeted {
    fn host(&self) -> String {
        self.host.clone()
    }

    fn answer(lookup: OpeningLookup, addresses: Result<Vec<String>, String>) -> Opening {
        let Self { task, handed, .. } = lookup.into_inner();
        opening(task.answer(&ported(addresses)), handed)
    }
}

/// A policy.
pub struct Judge(egress::Egress);

impl GuestPolicy for Judge {
    fn new(rules: Rules) -> Result<Policy, Failure> {
        let policy = egress::Egress::new(&Request::of(&rules)?.text())?;
        Ok(Policy::new(Self(policy)))
    }

    fn dialing(&self, dial: Dial, writes: Vec<SecretBorrow<'_>>) -> Dialing {
        let asked = Request::of(&dial).and_then(|dial| Ok((dial, Request::of(&writes)?)));
        match asked {
            Ok((dial, writes)) => dialing(self.0.dialing(&dial.text(), &writes.secrets())),
            Err(failure) => Dialing::Done(Err(failure.into())),
        }
    }

    fn opening(&self, handshake: Handshake<'_>) -> Opening {
        match Request::of(&handshake) {
            Ok(request) => {
                let secrets = request.secrets();
                let step = self.0.opening(&request.text(), &secrets);
                opening(step, secrets.into_iter().cloned().collect())
            }
            Err(failure) => Opening::Done(Err(failure.into())),
        }
    }
}

impl Guest for Component {
    type DialingLookup = Dialed;
    type OpeningLookup = Greeted;
    type Policy = Judge;

    fn internal_ranges() -> Result<Vec<String>, Failure> {
        quiet();
        Ok(answered(&egress::internal_ranges())?)
    }
}
