//! What a handle wrote, so it reads its own writes back.
//!
//! A forge may answer a read of a branch with the head it had before a
//! write it has just taken: GitHub does, while it checks each write against
//! the head it has. A handle that believed the answer would read its own
//! write as not made.
//!
//! A commit's id names it and everything before it, and no two commits
//! share one, so what tells an answer from before a write is the head it
//! names. The handle keeps the commit its last write made and the heads it
//! was answered before that write. An answer that names one of those heads
//! is from before the write, and the handle reads at its own commit
//! instead; an answer that names the commit itself is the write; and an
//! answer that names any other head is newer, and is believed, and
//! everything kept is forgotten.
//!
//! A file's revision would not do: on GitHub it is the hash of what the
//! file holds, so a file written back as it was has the revision it had,
//! and an answer of it says nothing of when.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// How many heads answered before the last write are kept, the newest:
/// past it the one answered longest ago is forgotten, and an answer that
/// names it is believed.
pub const MOST_HEADS: usize = 16;

/// How many answers in a row are overruled as from before the last write.
/// The next is believed, whatever it names: a branch set back by force to a
/// head the handle saw is then read as it is.
pub const MOST_OVERRULED: usize = 64;

/// The commit a handle's last write made, and the heads it was answered
/// before it.
#[derive(Debug, Default)]
pub(crate) struct Remembered {
    known: Mutex<Known>,
}

#[derive(Debug, Default)]
struct Known {
    /// The commit the last write made.
    wrote: Option<String>,
    /// The heads answered before it, the oldest first.
    older: VecDeque<String>,
    /// How many answers in a row were overruled.
    overruled: usize,
}

impl Known {
    /// Keeps `head` as one answered before the last write, in place of the
    /// one answered longest ago where [`MOST_HEADS`] are kept.
    fn note(&mut self, head: &str) {
        if self.older.iter().any(|older| older == head) {
            return;
        }
        if self.older.len() >= MOST_HEADS {
            self.older.pop_front();
        }
        self.older.push_back(head.to_owned());
    }
}

impl Remembered {
    fn known(&self) -> MutexGuard<'_, Known> {
        // A panic while it was held leaves whole entries alone.
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The commit the branch is read at, where the forge answered that its
    /// head is `head`: the handle's own last write where the answer is from
    /// before it, and `head` otherwise.
    pub(crate) fn read_at(&self, head: &str) -> String {
        let mut known = self.known();
        let Some(wrote) = known.wrote.clone() else {
            known.note(head);
            return head.to_owned();
        };
        if wrote == head {
            known.overruled = 0;
            return wrote;
        }
        let before = known.older.iter().any(|older| older == head);
        if before && known.overruled < MOST_OVERRULED {
            known.overruled = known.overruled.saturating_add(1);
            return wrote;
        }
        *known = Known::default();
        known.note(head);
        head.to_owned()
    }

    /// Keeps that the handle's write made `commit` on the branch as it was
    /// read at `at`, which is from before it, as the commit of the write
    /// before is.
    pub(crate) fn wrote(&self, commit: &str, at: &str) {
        let mut known = self.known();
        known.note(at);
        if let Some(before) = known.wrote.replace(commit.to_owned()) {
            known.note(&before);
        }
        known.overruled = 0;
    }

    /// Forgets everything, so the next answer is believed.
    pub(crate) fn forget(&self) {
        *self.known() = Known::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_believed_until_the_handle_writes() {
        let remembered = Remembered::default();
        assert_eq!(remembered.read_at("h1"), "h1");
        assert_eq!(remembered.read_at("h2"), "h2");
        assert_eq!(remembered.read_at("h1"), "h1");
    }

    #[test]
    fn an_answer_from_before_the_write_is_read_at_the_write() {
        let remembered = Remembered::default();
        assert_eq!(remembered.read_at("h1"), "h1");
        assert_eq!(remembered.read_at("h2"), "h2");
        remembered.wrote("c1", "h2");
        // Each head answered before the write is from before it.
        assert_eq!(remembered.read_at("h2"), "c1");
        assert_eq!(remembered.read_at("h1"), "c1");
        assert_eq!(remembered.read_at("c1"), "c1");
        assert_eq!(remembered.read_at("h1"), "c1");
    }

    #[test]
    fn the_head_a_write_was_made_on_is_from_before_it_though_never_answered() {
        let remembered = Remembered::default();
        remembered.wrote("c1", "h1");
        assert_eq!(remembered.read_at("h1"), "c1");
    }

    #[test]
    fn an_answer_that_names_another_head_is_newer_and_all_is_forgotten() {
        let remembered = Remembered::default();
        assert_eq!(remembered.read_at("h1"), "h1");
        remembered.wrote("c1", "h1");
        assert_eq!(remembered.read_at("n1"), "n1");
        // The write is forgotten with the heads before it: the branch is
        // believed again, whatever it answers.
        assert_eq!(remembered.read_at("h1"), "h1");
        assert_eq!(remembered.read_at("c1"), "c1");
    }

    #[test]
    fn the_newer_head_believed_is_from_before_the_next_write() {
        let remembered = Remembered::default();
        remembered.wrote("c1", "h1");
        assert_eq!(remembered.read_at("n1"), "n1");
        remembered.wrote("c2", "n2");
        assert_eq!(remembered.read_at("n1"), "c2");
    }

    #[test]
    fn the_write_before_is_from_before_the_next() {
        let remembered = Remembered::default();
        remembered.wrote("c1", "h1");
        assert_eq!(remembered.read_at("h1"), "c1");
        remembered.wrote("c2", "c1");
        for stale in ["h1", "c1"] {
            assert_eq!(remembered.read_at(stale), "c2", "{stale}");
        }
    }

    #[test]
    fn the_write_before_is_kept_though_the_next_was_read_before_it() {
        // Two calls of one handle at once: each read the branch at `h1`,
        // and the second's write lands on the first's.
        let remembered = Remembered::default();
        remembered.wrote("c1", "h1");
        remembered.wrote("c2", "h1");
        assert_eq!(remembered.read_at("c1"), "c2");
        assert_eq!(remembered.read_at("h1"), "c2");
    }

    #[test]
    fn a_file_written_back_as_it_was_does_not_mislead_it() {
        // A, B, A: another writer puts the first contents back after the
        // handle's write. Its commit is a head never answered before.
        let remembered = Remembered::default();
        assert_eq!(remembered.read_at("a"), "a");
        remembered.wrote("b", "a");
        assert_eq!(remembered.read_at("a-again"), "a-again");
    }

    #[test]
    fn at_most_the_newest_heads_are_kept() {
        let remembered = Remembered::default();
        let heads: Vec<String> = (0..=MOST_HEADS).map(|at| format!("h{at}")).collect();
        for head in &heads {
            assert_eq!(remembered.read_at(head), *head);
            // Answered twice, it is kept once.
            assert_eq!(remembered.read_at(head), *head);
        }
        assert_eq!(remembered.known().older.len(), MOST_HEADS);
        remembered.wrote("c1", &heads[MOST_HEADS]);
        // The newest sixteen are from before the write.
        assert_eq!(remembered.read_at(&heads[1]), "c1");
        assert_eq!(remembered.read_at(&heads[MOST_HEADS]), "c1");
        // The one answered longest ago was forgotten, and is believed.
        assert_eq!(remembered.read_at(&heads[0]), heads[0]);
    }

    #[test]
    fn as_many_heads_as_are_kept_are_all_kept() {
        let remembered = Remembered::default();
        let heads: Vec<String> = (0..MOST_HEADS).map(|at| format!("h{at}")).collect();
        for head in &heads {
            assert_eq!(remembered.read_at(head), *head);
        }
        remembered.wrote("c1", &heads[0]);
        assert_eq!(remembered.read_at(&heads[0]), "c1");
        assert_eq!(remembered.read_at(&heads[MOST_HEADS - 1]), "c1");
    }

    #[test]
    fn answers_are_overruled_so_many_times_in_a_row_and_then_believed() {
        let remembered = Remembered::default();
        remembered.wrote("c1", "h1");
        for _ in 0..MOST_OVERRULED {
            assert_eq!(remembered.read_at("h1"), "c1");
        }
        assert_eq!(remembered.read_at("h1"), "h1");
        assert_eq!(remembered.known().wrote, None);
    }

    #[test]
    fn an_answer_of_the_write_itself_starts_the_count_again() {
        let remembered = Remembered::default();
        remembered.wrote("c1", "h1");
        for _ in 0..MOST_OVERRULED {
            assert_eq!(remembered.read_at("h1"), "c1");
        }
        assert_eq!(remembered.read_at("c1"), "c1");
        for _ in 0..MOST_OVERRULED {
            assert_eq!(remembered.read_at("h1"), "c1");
        }
        assert_eq!(remembered.read_at("h1"), "h1");
    }

    #[test]
    fn a_write_starts_the_count_again() {
        let remembered = Remembered::default();
        remembered.wrote("c1", "h1");
        for _ in 0..MOST_OVERRULED {
            assert_eq!(remembered.read_at("h1"), "c1");
        }
        remembered.wrote("c2", "c1");
        for _ in 0..MOST_OVERRULED {
            assert_eq!(remembered.read_at("h1"), "c2");
        }
        assert_eq!(remembered.read_at("h1"), "h1");
    }

    #[test]
    fn what_is_forgotten_is_believed() {
        let remembered = Remembered::default();
        remembered.wrote("c1", "h1");
        remembered.forget();
        assert_eq!(remembered.read_at("h1"), "h1");
        assert_eq!(remembered.known().wrote, None);
    }
}
