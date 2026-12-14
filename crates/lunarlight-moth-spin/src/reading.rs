//! How much of a request's body is read before it is handed over.

/// The most of a body that is asked of the host at once.
const PART: u64 = 1 << 16;

/// A body being read, held to the application's body limit.
///
/// What the application refuses is not read whole: a body is read no
/// further than one byte past the limit, which is enough for the
/// application to refuse it `413`, and not at all where its
/// `Content-Length` announces more, which the application refuses by the
/// length it announces. A host that read more would hold what it was told
/// not to, and one that read less could not tell a body at the limit from
/// one past it.
#[derive(Debug)]
pub(crate) struct Reading {
    /// The most the application reads, where it has a body limit.
    most: Option<usize>,
    /// What was read.
    body: Vec<u8>,
    /// Whether it is read as far as it will be.
    done: bool,
}

impl Reading {
    /// A body held to `most`, the application's body limit where it has
    /// one, of a request whose `Content-Length` announces `announced`.
    pub(crate) fn new(most: Option<usize>, announced: Option<u64>) -> Self {
        let over = most.zip(announced).is_some_and(|(most, announced)| {
            u64::try_from(most).is_ok_and(|most| announced > most)
        });
        Self {
            most,
            body: Vec::new(),
            done: over,
        }
    }

    /// How many bytes to ask the host for next, where any more are read:
    /// a part at a time, and no more than one byte past the limit in all.
    pub(crate) fn wanted(&self) -> Option<u64> {
        if self.done {
            return None;
        }
        let Some(most) = self.most else {
            return Some(PART);
        };
        let room = most.saturating_add(1).saturating_sub(self.body.len());
        Some(u64::try_from(room).map_or(PART, |room| room.min(PART)))
    }

    /// Takes `part`, what the host answered, keeping no more than one byte
    /// past the limit.
    pub(crate) fn took(&mut self, part: &[u8]) {
        let room = self.most.map_or(part.len(), |most| {
            most.saturating_add(1).saturating_sub(self.body.len())
        });
        self.body.extend_from_slice(part.get(..room).unwrap_or(part));
        self.done = self.most.is_some_and(|most| self.body.len() > most);
    }

    /// The body has no more: the host closed it.
    pub(crate) fn ended(&mut self) {
        self.done = true;
    }

    /// What was read.
    pub(crate) fn into_body(self) -> Vec<u8> {
        self.body
    }
}

#[cfg(test)]
mod tests;
