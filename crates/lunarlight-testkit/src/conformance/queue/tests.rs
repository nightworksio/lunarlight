use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_queue::{DeadLetter, KvQueue, SenderError};
use lunarlight_store::{Current, Kv, StoreError};

use super::*;
use crate::conformance::flawed::{Flaw, Store};
use crate::testing::finished;
use crate::{FakeBacklog, FakeKv};

/// The minute every queue of the suite claims a message for.
const MINUTE: Duration = Duration::from_secs(60);

/// The queue over `kv`, held to the suite.
fn over<K: Kv + Current>(kv: K) -> Timed<KvQueue<K, StoppedClock>> {
    let clock = StoppedClock::default();
    let queue = KvQueue::new(kv, clock.clone(), MINUTE).unwrap();
    Timed::new(queue.batch(2), &clock)
}

#[test]
fn a_queue_over_a_store_passes_whatever_turns_its_consumers_take() {
    let kept = finished(queue_conformance().run(&over(FakeKv::default())));
    assert_eq!(kept, Ok(()));
    let interleaved = finished(queue_conformance().run(&over(Store::new(None))));
    assert_eq!(interleaved, Ok(()));
}

#[test]
fn the_fake_passes() {
    let clock = StoppedClock::default();
    let fake = FakeBacklog::new(&clock, MINUTE).unwrap();
    assert_eq!(
        finished(queue_conformance().run(&Timed::new(fake, &clock))),
        Ok(())
    );
}

#[test]
fn a_queue_over_a_store_written_wrong_fails_the_case_its_flaw_breaks() {
    for (flaw, case) in [
        (
            Flaw::WritesBlindly,
            "of consumers that ask at once one is handed a message",
        ),
        (
            Flaw::NeverDeletes,
            "a message set aside is kept with its reason until it is let go of",
        ),
        (
            Flaw::LeavesItEmpty,
            "a message set aside is kept with its reason until it is let go of",
        ),
        (
            Flaw::NeverReplaces,
            "a message is handed over once until its claim is over",
        ),
    ] {
        let failures =
            finished(queue_conformance().run(&over(Store::new(Some(flaw))))).unwrap_err();
        assert!(
            failures.cases().any(|failed| failed == case),
            "{flaw:?}: {failures}"
        );
    }
}

/// What a queue gets wrong though its store does what it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slip {
    /// It keeps another message than it is sent.
    KeepsAnother,
    /// It keeps a copy of each message beside it.
    KeepsACopy,
    /// It hands over again what it is told to set aside.
    TriesWhatIsAside,
    /// It says that it wrote whatever verdict it is handed.
    TakesALateVerdict,
    /// It tries again at once what is to wait.
    WaitsForNothing,
    /// It says it claims more at a time than it does.
    SaysItTakesMore,
    /// A message taken up again has a try behind it.
    CountsATry,
    /// It says it let go of whatever it is asked to.
    LetsGoOfAny,
    /// It says it let go of nothing.
    LetsGoOfNone,
    /// It says it let go of what is set aside, once, and did not.
    OnlySaysItLetGo,
    /// It lists nothing that is set aside.
    ListsNone,
    /// It lists what is set aside from the last.
    ListsBackwards,
    /// It keeps a reason of its own.
    KeepsItsReason,
    /// It counts one more taken up than there was.
    CountsOneMore,
    /// It says it took all three up, and did not.
    LeavesThemAside,
    /// It hands a batch over from the last.
    HandsOverBackwards,
    /// It writes the last of a batch of more than one done, and hands it not
    /// over.
    LosesTheLast,
    /// It lets go of nothing that is done.
    PilesUp,
}

/// A queue that slips up as told.
struct Slipping {
    fake: FakeBacklog,
    slip: Slip,
    /// Whether it said that it let go of something.
    said: AtomicBool,
}

impl Backlog for Slipping {
    fn most(&self) -> u32 {
        if self.slip == Slip::SaysItTakesMore {
            return u32::MAX;
        }
        self.fake.most()
    }

    async fn claim(&self, queue: &QueueName) -> Result<Vec<Delivery>, StoreError> {
        let mut claimed = self.fake.claim(queue).await?;
        if self.slip == Slip::HandsOverBackwards {
            claimed.reverse();
        }
        if self.slip == Slip::LosesTheLast
            && claimed.len() > 1
            && let Some(last) = claimed.pop()
        {
            let done = Verdict::Done;
            self.fake.settle(queue, &last.claim(), &done).await?;
        }
        Ok(claimed)
    }

    async fn settle(
        &self,
        queue: &QueueName,
        claim: &Claim,
        verdict: &Verdict,
    ) -> Result<bool, StoreError> {
        let verdict = match (self.slip, verdict) {
            (Slip::KeepsItsReason, Verdict::Aside(_)) => aside("it failed"),
            (Slip::TriesWhatIsAside, Verdict::Aside(_))
            | (Slip::WaitsForNothing, Verdict::Again { .. }) => again(Duration::ZERO),
            _ => verdict.clone(),
        };
        let written = self.fake.settle(queue, claim, &verdict).await?;
        Ok(written || self.slip == Slip::TakesALateVerdict)
    }

    async fn aside(&self, queue: &QueueName, most: u32) -> Result<Vec<DeadLetter>, StoreError> {
        let mut letters = self.fake.aside(queue, most).await?;
        match self.slip {
            Slip::ListsNone => letters.clear(),
            Slip::ListsBackwards => letters.reverse(),
            _ => {}
        }
        Ok(letters)
    }

    async fn revive(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        let revived = self.fake.revive(queue, id).await?;
        if self.slip == Slip::CountsATry {
            for delivery in self.fake.claim(queue).await? {
                let verdict = again(Duration::ZERO);
                self.fake.settle(queue, &delivery.claim(), &verdict).await?;
            }
        }
        Ok(revived)
    }

    async fn revive_all(&self, queue: &QueueName) -> Result<u64, StoreError> {
        if self.slip == Slip::LeavesThemAside {
            return Ok(3);
        }
        let revived = self.fake.revive_all(queue).await?;
        Ok(revived.saturating_add(u64::from(self.slip == Slip::CountsOneMore)))
    }

    async fn discard(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        if self.slip == Slip::OnlySaysItLetGo {
            let is_kept = !self.fake.aside(queue, 1).await?.is_empty();
            return Ok(is_kept && !self.said.swap(true, Ordering::SeqCst));
        }
        let discarded = self.fake.discard(queue, id).await?;
        Ok(match self.slip {
            Slip::LetsGoOfAny => true,
            Slip::LetsGoOfNone => false,
            _ => discarded,
        })
    }

    async fn forget(&self, queue: &QueueName, older_than: Duration) -> Result<u64, StoreError> {
        let forgotten = self.fake.forget(queue, older_than).await?;
        let piled = if self.slip == Slip::PilesUp { 40 } else { 0 };
        Ok(forgotten.max(piled))
    }
}

impl Sender for Slipping {
    async fn send(&self, queue: &QueueName, messages: Vec<Outgoing>) -> Result<(), SenderError> {
        let another = |id: &str| {
            let (words, id) = (named("another").unwrap(), MessageId::new(id).unwrap());
            words.outgoing(id, &Word("another".to_owned())).unwrap()
        };
        let kept = |sent: Outgoing| match self.slip {
            Slip::KeepsAnother => vec![another(sent.id().as_str())],
            Slip::KeepsACopy => vec![another(&format!("{}-copy", sent.id().as_str())), sent],
            _ => vec![sent],
        };
        let messages = messages.into_iter().flat_map(kept).collect();
        self.fake.send(queue, messages).await
    }
}

/// Each slip, a case it breaks, and what that case says of it.
const SLIPS: [(Slip, &str, &str); 20] = [
    (
        Slip::KeepsAnother,
        "a message is handed over once until its claim is over",
        "a message was not handed over as the event it was sent as",
    ),
    (
        Slip::KeepsACopy,
        "a message sent twice is kept as it was first sent",
        "a message sent twice was handed over twice",
    ),
    (
        Slip::TakesALateVerdict,
        "a message that is done is not handed over though it is sent again",
        "a claim that was over wrote a verdict",
    ),
    (
        Slip::TakesALateVerdict,
        "a claim that is over writes nothing",
        "a claim that was over wrote a verdict",
    ),
    (
        Slip::TriesWhatIsAside,
        "a message set aside is kept with its reason until it is let go of",
        "a message set aside was handed over",
    ),
    (
        Slip::WaitsForNothing,
        "a message that failed comes back after its wait",
        "a message came back before its wait was over",
    ),
    (
        Slip::SaysItTakesMore,
        "a poll hands each message to its consumer and counts what came of it",
        "a poll miscounted a whole batch",
    ),
    (
        Slip::CountsATry,
        "a claim from before a message was taken up again writes nothing",
        "the tries of a message taken up were not counted from none",
    ),
    (
        Slip::LetsGoOfAny,
        "a message set aside is kept with its reason until it is let go of",
        "a message that waits was let go of as one set aside",
    ),
    (
        Slip::LetsGoOfNone,
        "a message set aside is kept with its reason until it is let go of",
        "a message set aside was not let go of once",
    ),
    (
        Slip::OnlySaysItLetGo,
        "a message set aside is kept with its reason until it is let go of",
        "a message let go of was listed still",
    ),
    (
        Slip::ListsNone,
        "a message set aside is kept with its reason until it is let go of",
        "a message set aside was not listed",
    ),
    (
        Slip::ListsBackwards,
        "every message set aside is taken up again at once",
        "other than the first set aside were listed",
    ),
    (
        Slip::KeepsItsReason,
        "a message set aside is kept with its reason until it is let go of",
        "a message set aside was kept as another",
    ),
    (
        Slip::CountsOneMore,
        "every message set aside is taken up again at once",
        "other than those set aside were taken up again",
    ),
    (
        Slip::LeavesThemAside,
        "every message set aside is taken up again at once",
        "a message taken up again was set aside still",
    ),
    (
        Slip::HandsOverBackwards,
        "the first due are handed over first and in the order they were sent",
        "other than the first two due were handed over",
    ),
    (
        Slip::LosesTheLast,
        "a long queue behind messages set aside is handed over whole the first due first",
        "a long queue was not handed over whole, the first due first",
    ),
    (
        Slip::PilesUp,
        "a message forgotten is a new one",
        "other than the one done before was forgotten",
    ),
    (
        Slip::PilesUp,
        "what is done does not pile up",
        "what was done long ago was not let go of",
    ),
];

#[test]
fn a_queue_that_slips_up_is_told_what_it_did() {
    for (slip, case, told) in SLIPS {
        let clock = StoppedClock::default();
        let fake = FakeBacklog::new(&clock, MINUTE).unwrap();
        let said = AtomicBool::new(false);
        let queue = Timed::new(Slipping { fake, slip, said }, &clock);
        let failures = finished(queue_conformance().run(&queue)).unwrap_err();
        let told = format!("- {case}: {told}");
        assert!(failures.to_string().contains(&told), "{slip:?}: {failures}");
    }
}
