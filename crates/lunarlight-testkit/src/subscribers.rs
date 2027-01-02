//! Who is sent an application's webhooks, and what it is told of them, in
//! memory.

use std::collections::BTreeMap;

use lunarlight_pace::WorkError;
use lunarlight_webhook_sender::{Notice, Subscriber, SubscriberId, Subscribers};

use crate::awaited::awaited;
use crate::held::Held;

/// A [`Subscribers`] in memory: those a test names, and nobody by any other
/// id. It keeps each [`Notice`] it takes, and can be told to fail.
#[derive(Debug, Default)]
pub struct FakeSubscribers {
    held: Held<Kept>,
}

#[derive(Default)]
struct Kept {
    subscribers: BTreeMap<SubscriberId, Subscriber>,
    told: Vec<Notice>,
    fails: Option<WorkError>,
    fails_notice: Option<WorkError>,
}

impl FakeSubscribers {
    /// These, and `subscriber` under `id`, in place of any it had.
    #[must_use]
    pub fn with(self, id: SubscriberId, subscriber: Subscriber) -> Self {
        self.held.lock().subscribers.insert(id, subscriber);
        self
    }

    /// Fails the next search for a subscriber with `failure`.
    pub fn fail_next(&self, failure: WorkError) {
        self.held.lock().fails = Some(failure);
    }

    /// Fails the next notice with `failure`, and does not keep it.
    pub fn fail_next_notice(&self, failure: WorkError) {
        self.held.lock().fails_notice = Some(failure);
    }

    /// Every notice it took, in order.
    #[must_use]
    pub fn told(&self) -> Vec<Notice> {
        self.held.lock().told.clone()
    }

    fn found(&self, id: &SubscriberId) -> Result<Option<Subscriber>, WorkError> {
        let mut held = self.held.lock();
        match held.fails.take() {
            Some(failure) => Err(failure),
            None => Ok(held.subscribers.get(id).cloned()),
        }
    }

    fn take(&self, notice: &Notice) -> Result<(), WorkError> {
        let mut held = self.held.lock();
        if let Some(failure) = held.fails_notice.take() {
            return Err(failure);
        }
        held.told.push(notice.clone());
        Ok(())
    }
}

impl Subscribers for FakeSubscribers {
    async fn find(&self, id: &SubscriberId) -> Result<Option<Subscriber>, WorkError> {
        awaited(|| self.found(id)).await
    }

    async fn told(&self, notice: &Notice) -> Result<(), WorkError> {
        awaited(|| self.take(notice)).await
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::Secret;
    use lunarlight_webhook_sender::OffKind;

    use super::*;
    use crate::testing::finished;

    fn id(text: &str) -> SubscriberId {
        SubscriberId::new(text).unwrap()
    }

    #[test]
    fn a_subscriber_is_found_by_its_id_and_a_search_can_fail() {
        let one = Subscriber::new("https://one.example/", Secret::new("whsec_AAAA"));
        let subscribers = FakeSubscribers::default().with(id("one"), one);
        let down = WorkError::again("down");
        subscribers.fail_next(down.clone());
        assert_eq!(finished(subscribers.find(&id("one"))).unwrap_err(), down);
        assert!(finished(subscribers.find(&id("one"))).unwrap().is_some());
        assert!(finished(subscribers.find(&id("two"))).unwrap().is_none());
        assert_eq!(format!("{subscribers:?}"), "FakeSubscribers { held: .. }");
    }

    #[test]
    fn each_notice_is_kept_but_the_one_told_to_fail() {
        let subscribers = FakeSubscribers::default();
        let (subscriber, why) = (id("one"), OffKind::Gone);
        let notice = Notice::SwitchedOff { subscriber, why };
        let busy = WorkError::again("busy");
        subscribers.fail_next_notice(busy.clone());
        // The port's method, beside the fake's own of the same name.
        let told = || finished(Subscribers::told(&subscribers, &notice));
        assert_eq!(told(), Err(busy));
        assert_eq!(told(), Ok(()));
        assert_eq!(subscribers.told(), [notice]);
    }
}
