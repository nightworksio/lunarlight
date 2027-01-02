//! A key-value store whose values are kept over numbered keys of another.
//!
//! Some stores hold only small values: an edge store may take a kilobyte at
//! a key, where a private key in PEM or a token's claims are several. Such a
//! value is cut into pieces of at most the store's size, each kept at a key
//! of its own and numbered from 1, and joined in order when it is read.
//!
//! Pieces kept at their own keys are written one at a time, and a reader
//! between two writes would join the start of one value with the end of
//! another. So a value has a **head** as well, at its key with the part `0`
//! after it, and the head is what a write is conditional on: a value small
//! enough is the head itself, and a larger one's head names the generation
//! its pieces were written under and how many there are. The pieces of a
//! generation are at the value's key with the generation and the piece's
//! number after it, as `["notes", "a", "0c1d…", "2"]`.
//!
//! - **A write writes its pieces first**, under a generation drawn for it,
//!   which nothing reads yet, and then swaps the head at the versionstamp it
//!   was given. Of several writers, the one whose swap is taken has its
//!   value read, and the others delete their pieces. The pieces of the value
//!   that was replaced are deleted after the swap.
//! - **A read reads the head and then its pieces.** A piece that is gone was
//!   deleted by a writer that replaced the head in between, so the head is
//!   read again. A piece gone while its head is still there is refused:
//!   nothing of this store deletes it.
//! - **The versionstamp is the head's**, so one is never given out again
//!   where the store beneath never gives one out again.
//!
//! Two keys never share a key beneath: a head's last part is `0` and a
//! piece's is its number, which is never `0`, and a piece has a part more
//! than the head of a key of the same length.

use std::collections::BTreeMap;
use std::fmt;

use lunarlight_bytes::Reader;
use lunarlight_rand::Random;

use crate::current::Current;
use crate::error::{FailedKind, StoreError};
use crate::kv::{Kv, Pair, Stamped, Versionstamp, key_held, value_held};
use crate::messages;
use crate::page::{Cursor, Page, PageSize};
use crate::together::{Together, Write};

/// The last part of the key a head is kept at.
const HEAD: &str = "0";

/// The first byte of a head that is the whole value, which follows it.
const WHOLE: u8 = 0;

/// The first byte of a head that names the pieces: the eight bytes of their
/// generation and the four of their count follow, most significant first.
const SPLIT: u8 = 1;

/// How long the head of a value in pieces is: its first byte, the
/// generation and the count.
const SPLIT_HEAD: usize = 13;

/// How often a value is read again because it was replaced between the read
/// of its head and the read of its pieces.
const MOST_READS: usize = 8;

/// The most bytes the parts a piece's key adds to the key of its value
/// take, as [`key_bytes`](crate::key_bytes) counts them: sixteen digits
/// of its generation and up to ten of its number, and a byte for each.
/// A head's key adds less, one part of one byte.
const MOST_PIECE_KEY_BYTES: usize = 17 + 11;

/// What a head says.
enum Head<'a> {
    /// The value is the head's own bytes.
    Whole(&'a [u8]),
    /// The value is `count` pieces, written under `generation`.
    Split { generation: u64, count: u32 },
}

/// What the head `value` says, of a store that keeps a value in at most
/// `most` pieces.
fn read(value: &[u8], most: u32) -> Result<Head<'_>, StoreError> {
    let unread = || StoreError::refused("a head is not one this store writes");
    let mut reader = Reader::new(value);
    match reader.byte() {
        Ok(WHOLE) => Ok(Head::Whole(reader.left())),
        Ok(SPLIT) => {
            let (generation, count) = split(&mut reader).map_err(|_| unread())?;
            if count == 0 {
                return Err(unread());
            }
            if count > most {
                return Err(StoreError::refused(format!(
                    "a value is kept in {count} pieces, and this store reads at most {most}"
                )));
            }
            Ok(Head::Split { generation, count })
        }
        _ => Err(unread()),
    }
}

/// The generation and the count of a head that names its pieces, read
/// after its first byte, with nothing after them.
fn split(reader: &mut Reader<'_>) -> Result<(u64, u32), lunarlight_bytes::Error> {
    let generation = reader.u64()?;
    let count = reader.u32()?;
    reader.end()?;
    Ok((generation, count))
}

/// The key the head of the value at `key` is kept at.
fn head(key: &[String]) -> Vec<String> {
    let mut head = key.to_vec();
    head.push(HEAD.to_owned());
    head
}

/// The key piece `number` of the value at `key` is kept at, of those
/// written under `generation`.
fn piece(key: &[String], generation: u64, number: u32) -> Vec<String> {
    let mut piece = key.to_vec();
    piece.push(format!("{generation:016x}"));
    piece.push(number.to_string());
    piece
}

/// Why a store of pieces was not made: a piece too small to hold a head,
/// or no piece at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoRoom;

impl NoRoom {
    /// The word for this refusal, `no_room`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "no_room"
    }
}

lunarlight_said::says!(NoRoom => messages::room(SPLIT_HEAD));

impl std::error::Error for NoRoom {}

/// A [`Kv`] that keeps each value over numbered keys of the store beneath
/// it, none of them holding more than a piece's bytes.
///
/// It is a `Kv` itself, so whatever is written over a `Kv` is written over
/// this one unchanged. A value's head, at its key with the part `0` after
/// it, is the value itself or names the pieces written before it, and a
/// write swaps the head last, so a reader never joins the pieces of two
/// values.
pub struct Pieced<K, R> {
    kv: K,
    random: R,
    piece: usize,
    most: u32,
}

impl<K, R> Pieced<K, R> {
    /// The fewest bytes a piece may hold: the length of the head of a value
    /// in pieces, which a store that holds less could not keep.
    pub const LEAST: usize = SPLIT_HEAD;

    /// `kv`, with no value of it longer than `piece` bytes, and a value kept
    /// in at most `most` pieces. Each generation of pieces is drawn from
    /// `random`.
    ///
    /// The largest value kept is `piece` bytes `most` times. A value shorter
    /// than `piece` is kept in its head alone.
    ///
    /// # Errors
    ///
    /// [`NoRoom`] where `piece` is less than [`LEAST`](Self::LEAST), or
    /// `most` is zero.
    pub fn new(kv: K, random: R, piece: usize, most: u32) -> Result<Self, NoRoom> {
        if piece < SPLIT_HEAD || most == 0 {
            return Err(NoRoom);
        }
        Ok(Self {
            kv,
            random,
            piece,
            most,
        })
    }

    /// How many bytes a piece holds at most.
    #[must_use]
    pub const fn piece(&self) -> usize {
        self.piece
    }

    /// How many pieces a value is kept in at most.
    #[must_use]
    pub const fn most(&self) -> u32 {
        self.most
    }
}

/// Shows the sizes, never the store or the source: what is behind them is
/// the application's.
impl<K, R> fmt::Debug for Pieced<K, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pieced")
            .field("piece", &self.piece)
            .field("most", &self.most)
            .finish_non_exhaustive()
    }
}

impl<K: Kv, R: Random> Pieced<K, R> {
    /// The value at `key`, joined from the head and the pieces it names.
    async fn value(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let at = head(key);
        let mut missed = None;
        for _ in 0..MOST_READS {
            let Some(held) = self.kv.get(&at).await? else {
                return Ok(None);
            };
            if let Some(value) = self.joined(key, &held.value).await? {
                return Ok(Some(Stamped {
                    value,
                    versionstamp: held.versionstamp,
                }));
            }
            if missed.as_ref() == Some(&held.versionstamp) {
                return Err(StoreError::refused(
                    "a piece of a value is gone, which nothing of this store deletes",
                ));
            }
            missed = Some(held.versionstamp);
        }
        Err(StoreError::unavailable(
            "a value was replaced each time it was read",
        ))
    }

    /// The value the head `held` of `key` says, or `None` where one of its
    /// pieces is gone.
    async fn joined(&self, key: &[String], held: &[u8]) -> Result<Option<Vec<u8>>, StoreError> {
        let (generation, count) = match read(held, self.most)? {
            Head::Whole(value) => return Ok(Some(value.to_vec())),
            Head::Split { generation, count } => (generation, count),
        };
        let mut value = Vec::new();
        for number in 1..=count {
            let Some(piece) = self.kv.get(&piece(key, generation, number)).await? else {
                return Ok(None);
            };
            value.extend(piece.value);
        }
        Ok(Some(value))
    }

    /// The head that keeps `value` at `key`, and the pieces written for it
    /// with their versionstamps, which nothing reads until the head is
    /// swapped.
    async fn written(&self, key: &[String], value: Vec<u8>) -> Result<Written, StoreError> {
        if value.len() < self.piece {
            let mut head = vec![WHOLE];
            head.extend(value);
            return Ok((head, Vec::new()));
        }
        let mut drawn = [0; 8];
        self.random
            .fill(&mut drawn)
            .map_err(StoreError::unavailable)?;
        let generation = u64::from_be_bytes(drawn);
        let mut pieces = Vec::new();
        // The value was held to `most` pieces before its head was read, so
        // every piece is numbered.
        let mut count = 0;
        for (bytes, number) in value.chunks(self.piece).zip(1..=self.most) {
            count = number;
            let at = piece(key, generation, number);
            match self.kv.set_if(&at, bytes.to_vec(), None).await {
                Ok(Some(versionstamp)) => pieces.push((at, versionstamp)),
                Ok(None) => {
                    self.dropped(pieces).await;
                    return Err(StoreError::refused(
                        "a piece was to be written at a key another piece holds",
                    ));
                }
                Err(error) => {
                    self.dropped(pieces).await;
                    return Err(error);
                }
            }
        }
        let mut head = vec![SPLIT];
        head.extend(generation.to_be_bytes());
        head.extend(count.to_be_bytes());
        Ok((head, pieces))
    }

    /// Deletes `pieces`, which this writer wrote and nothing reads. A piece
    /// that is not deleted stays where nothing reads it.
    async fn dropped(&self, pieces: Vec<(Vec<String>, Versionstamp)>) {
        for (at, versionstamp) in pieces {
            let _ = self.kv.delete_if(&at, versionstamp).await;
        }
    }

    /// Deletes the pieces the head `replaced` of `key` named, once another
    /// head or none has taken its place. A piece that is not deleted stays
    /// where nothing reads it.
    async fn cleared(&self, key: &[String], replaced: &[u8]) {
        let Ok(Head::Split { generation, count }) = read(replaced, self.most) else {
            return;
        };
        for number in 1..=count {
            let at = piece(key, generation, number);
            if let Ok(Some(held)) = self.kv.get(&at).await {
                let _ = self.kv.delete_if(&at, held.versionstamp).await;
            }
        }
    }
}

/// A head to swap in, and the pieces written for it.
type Written = (Vec<u8>, Vec<(Vec<String>, Versionstamp)>);

impl<K: Kv, R: Random> Pieced<K, R> {
    /// What each of `writes` replaces: the head of its key, read and held to
    /// what the write expects, and nothing for a check, which replaces none
    /// of it. Or the write whose head is not at what it expects.
    async fn heads(
        &self,
        writes: &[Write],
    ) -> Result<Result<Vec<Option<Stamped>>, Together>, StoreError> {
        let mut heads = Vec::with_capacity(writes.len());
        for (place, write) in writes.iter().enumerate() {
            let held = self.kv.get(&head(write.key())).await?;
            if held.as_ref().map(|held| &held.versionstamp) != write.expected() {
                let key = write.key().to_vec();
                return Ok(Err(Together::Moved { place, key }));
            }
            heads.push(held.filter(|_| !matches!(write, Write::Check { .. })));
        }
        Ok(Ok(heads))
    }

    /// The writes of the heads beneath that make `writes`, with the pieces
    /// of each written first, and those pieces, which nothing reads until
    /// a head names them. Where one could not be written, the pieces of the
    /// others are deleted.
    async fn swaps(&self, writes: Vec<Write>) -> Result<(Vec<Write>, Pieces), StoreError> {
        let mut swaps = Vec::with_capacity(writes.len());
        let mut pieces = Vec::new();
        for write in writes {
            match write {
                Write::Set {
                    key,
                    value,
                    expected,
                } => match self.written(&key, value).await {
                    Ok((value, written)) => {
                        pieces.extend(written);
                        swaps.push(Write::Set {
                            key: head(&key),
                            value,
                            expected,
                        });
                    }
                    Err(error) => {
                        self.dropped(pieces).await;
                        return Err(error);
                    }
                },
                Write::Delete { key, expected } => swaps.push(Write::Delete {
                    key: head(&key),
                    expected,
                }),
                Write::Check { key, expected } => swaps.push(Write::Check {
                    key: head(&key),
                    expected,
                }),
            }
        }
        Ok((swaps, pieces))
    }
}

/// The pieces written for the values of a batch, with their versionstamps.
type Pieces = Vec<(Vec<String>, Versionstamp)>;

/// As current as the store beneath: a value's pieces are never written over,
/// so its head, read as it is, names pieces that are all there.
impl<K: Current, R> Current for Pieced<K, R> {}

impl<K: Kv, R: Random> Kv for Pieced<K, R> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        if key.is_empty() {
            return Err(StoreError::partless());
        }
        self.value(key).await
    }

    /// The head is read first, so a write that cannot be taken writes no
    /// pieces, and the pieces of the value it replaces are known.
    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        if key.is_empty() {
            return Err(StoreError::partless());
        }
        key_held(key, self.most_key())?;
        value_held(&value, self.most_value())?;
        let at = head(key);
        let held = self.kv.get(&at).await?;
        if held.as_ref().map(|held| &held.versionstamp) != expected.as_ref() {
            return Ok(None);
        }
        let (written, pieces) = self.written(key, value).await?;
        // A swap the store did not answer may have been kept all the same,
        // and its pieces with it, so they are left where they are.
        let Some(versionstamp) = self.kv.set_if(&at, written, expected).await? else {
            self.dropped(pieces).await;
            return Ok(None);
        };
        if let Some(held) = held {
            self.cleared(key, &held.value).await;
        }
        Ok(Some(versionstamp))
    }

    /// The store beneath says it, as every write is conditional on one of
    /// its own.
    fn one_wins(&self) -> bool {
        self.kv.one_wins()
    }

    /// The store beneath says it, as a batch is one of its heads.
    fn together(&self) -> usize {
        self.kv.together()
    }

    /// Each head is read first, so a batch that cannot be taken writes no
    /// pieces. The pieces of every value are written next, under
    /// generations nothing reads yet, and the heads are swapped together,
    /// in one batch of the store beneath. So a reader finds every value of
    /// the batch or none, and the pieces of the values replaced are deleted
    /// after.
    async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        Write::checked(&writes, self.kv.together())?;
        Write::held(&writes, self.most_key(), self.most_value())?;
        let held = match self.heads(&writes).await? {
            Ok(held) => held,
            Err(moved) => return Ok(moved),
        };
        let keys: Vec<Vec<String>> = writes.iter().map(|write| write.key().to_vec()).collect();
        let (swaps, pieces) = self.swaps(writes).await?;
        let written = match self.kv.write_together(swaps).await {
            Ok(Together::Written(written)) => written,
            // A batch the store did not answer may have been kept all the
            // same, and its pieces with it, so they are left where they are.
            Err(error) if error.failed() == FailedKind::Unavailable => return Err(error),
            Err(error) => {
                self.dropped(pieces).await;
                return Err(error);
            }
            Ok(Together::Moved { place, .. }) => {
                self.dropped(pieces).await;
                let key = keys.into_iter().nth(place).ok_or_else(|| {
                    StoreError::refused("the store beneath moved at a write it was not given")
                })?;
                return Ok(Together::Moved { place, key });
            }
        };
        for (key, held) in keys.iter().zip(held) {
            if let Some(held) = held {
                self.cleared(key, &held.value).await;
            }
        }
        Ok(Together::Written(written))
    }

    /// Less than the store beneath keeps by the parts a piece's key adds,
    /// so every piece of a key it keeps is kept there.
    fn most_key(&self) -> usize {
        self.kv.most_key().saturating_sub(MOST_PIECE_KEY_BYTES)
    }

    /// As many pieces as it keeps, each full; or, where the store beneath holds
    /// no whole piece, what it holds of a value kept in its head alone, after
    /// the byte that says it is.
    fn most_value(&self) -> usize {
        let beneath = self.kv.most_value();
        if beneath < self.piece {
            return beneath.saturating_sub(1);
        }
        self.piece
            .saturating_mul(usize::try_from(self.most).unwrap_or(usize::MAX))
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        if key.is_empty() {
            return Err(StoreError::partless());
        }
        let at = head(key);
        let Some(held) = self.kv.get(&at).await? else {
            return Ok(false);
        };
        // A head read at another versionstamp names other pieces than the
        // one deleted would, so the delete is not asked for.
        if held.versionstamp != expected {
            return Ok(false);
        }
        if !self.kv.delete_if(&at, expected).await? {
            return Ok(false);
        }
        self.cleared(key, &held.value).await;
        Ok(true)
    }

    /// Each head under `prefix` is joined from the pieces listed with it. A
    /// value whose pieces were replaced while the store was listed is read
    /// again by itself, and one deleted by then is left out.
    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let beneath: BTreeMap<Vec<String>, Vec<u8>> = self
            .kv
            .list(prefix)
            .await?
            .into_iter()
            .map(|pair| (pair.key, pair.value))
            .collect();
        let mut pairs = Vec::new();
        for (at, held) in &beneath {
            // A store lists only keys longer than the prefix, so a head is
            // one of a value under it where the key it heads is longer too.
            let key = match at.split_last() {
                Some((last, key)) if last == HEAD && key.len() > prefix.len() => key,
                _ => continue,
            };
            let listed = match read(held, self.most)? {
                Head::Whole(value) => Some(value.to_vec()),
                Head::Split { generation, count } => (1..=count)
                    .map(|number| beneath.get(&piece(key, generation, number)))
                    .map(|piece| piece.map(Vec::as_slice))
                    .collect::<Option<Vec<&[u8]>>>()
                    .map(|pieces| pieces.concat()),
            };
            let value = match listed {
                Some(value) => Some(value),
                None => self.value(key).await?.map(|stamped| stamped.value),
            };
            if let Some(value) = value {
                pairs.push(Pair {
                    key: key.to_vec(),
                    value,
                });
            }
        }
        Ok(pairs)
    }

    /// Each head under `prefix` names a key, so the keys beneath are read
    /// alone, and no head or piece is: in the order of the heads, as a list
    /// answers them.
    async fn keys(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
        let mut beneath = self.kv.keys(prefix).await?;
        beneath.sort();
        Ok(beneath
            .into_iter()
            .filter_map(|at| headed(prefix, at))
            .collect())
    }

    /// A page is the store's beneath with every key left out that is no
    /// head, and its cursor is that store's, which stands after a head or
    /// a piece alike. So a page holds as many keys as the page beneath
    /// holds heads, which may be none while pieces are left to read past.
    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        let beneath = self.kv.page(prefix, after, size).await?;
        let heads = beneath.keys.into_iter();
        Ok(Page {
            keys: heads.filter_map(|at| headed(prefix, at)).collect(),
            next: beneath.next,
        })
    }
}

/// The key `at` is the head of, where it is the head of a key under
/// `prefix`: as a list tells a head, by its last part and the length of
/// the key it heads.
fn headed(prefix: &[String], mut at: Vec<String>) -> Option<Vec<String>> {
    let last = at.pop()?;
    (last == HEAD && at.len() > prefix.len()).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kv::key_bytes;

    #[test]
    fn a_piece_s_key_adds_at_most_what_is_kept_back_for_it() {
        let key = vec!["k".to_owned()];
        let longest = piece(&key, u64::MAX, u32::MAX);
        assert_eq!(
            key_bytes(&longest),
            key_bytes(&key).saturating_add(MOST_PIECE_KEY_BYTES)
        );
        assert!(key_bytes(&head(&key)) < key_bytes(&key).saturating_add(MOST_PIECE_KEY_BYTES));
    }
}
