//! What is left of a message whose work is done: the mark that it was, made as
//! its value is let go of, and let go of itself once it is old.

use lunarlight_clock::Clock;
use lunarlight_store::due::Stretch;
use lunarlight_store::{Kv, Stamped, StoreError, Together, Versionstamp, Write};

use super::written::done_at;
use super::{DONE, HELD, KvQueue, MARK, PLACE};
use crate::name::{MessageId, QueueName};

/// How many times a claim looks for marks no other consumer is looking at.
const TRIED: u32 = 3;

impl<K: Kv, C: Clock> KvQueue<K, C> {
    /// Makes the mark of the message `id` of `queue`, and lets go of what `at`
    /// is the version of. `done` is the instant its work was done at, and the
    /// number of the claim it was done by. A mark that is there is left as it
    /// is. None is made of one done longer ago than is remembered: it could
    /// stand beside a new message sent under the id.
    ///
    /// The two are one write where the store makes them together. Where it does
    /// not, or the mark is there, the mark is made first, so that one or the
    /// other always says that the message was done; and only where the message
    /// is still the one read, which its claim's number tells. Another consumer
    /// may have tidied it away, its mark been forgotten and its id sent again
    /// since, and a mark beside that new message would have it let go of
    /// unhandled.
    pub(super) async fn tidied(
        &self,
        queue: &QueueName,
        id: &MessageId,
        done: (i64, i64),
        at: Versionstamp,
    ) -> Result<(), StoreError> {
        let (held, (done_at, claims)) = (self.key(HELD, queue, id), done);
        if done_at >= self.now().saturating_sub(self.remembered) {
            let key = self.key(DONE, queue, id);
            let mark = format!("{MARK} {done_at}").into_bytes();
            let writes = vec![
                Write::Set {
                    key: key.clone(),
                    value: mark.clone(),
                    expected: None,
                },
                Write::Delete {
                    key: held.clone(),
                    expected: at.clone(),
                },
            ];
            if Together::made(&self.kv, writes).await? == Some(true) {
                return Ok(());
            }
            let still = self.held(queue, id).await?.and_then(|(row, _)| row);
            if still.is_none_or(|row| row.claims != claims) {
                return Ok(());
            }
            self.kv.set_if(&key, mark, None).await?;
        }
        self.kv.delete_if(&held, at).await?;
        Ok(())
    }

    /// Lets go of the old ones among the next marks of `queue`, twice as many
    /// marks as a claim hands messages over.
    ///
    /// Of the consumers that take the same stretch at once one moves the place
    /// on, and another takes the stretch after it, or the same one where it has
    /// tried [`TRIED`] times.
    pub(super) async fn cleared(&self, queue: &QueueName) -> Result<(), StoreError> {
        let (under, place) = (self.of(DONE, queue), self.of(PLACE, queue));
        let most = self.batched().saturating_mul(2);
        let mut stretch = Stretch::next(&self.kv, &under, &place, most).await?;
        for _ in 1..TRIED {
            if stretch.is_ours {
                break;
            }
            stretch = Stretch::next(&self.kv, &under, &place, most).await?;
        }
        let before = self.now().saturating_sub(self.remembered);
        for key in stretch.keys {
            let mark = self.kv.get(&key).await?;
            let is_old = |mark: &Stamped| done_at(&mark.value).is_some_and(|done| done < before);
            if let Some(mark) = mark.filter(is_old) {
                self.kv.delete_if(&key, mark.versionstamp).await?;
            }
        }
        Ok(())
    }
}
