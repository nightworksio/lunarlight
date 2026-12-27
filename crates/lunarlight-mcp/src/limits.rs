//! How much a server, a session and a stream take on.

/// The most a server, a session and a stream take on. Each bound refuses
/// what passes it, so a client costs what the caller allowed and no more.
///
/// [`Default`] gives the bounds in the constants beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    depth: usize,
    entries: usize,
    page: usize,
    name: usize,
    uri: usize,
    pending: usize,
    batch: usize,
    events: usize,
    held: usize,
}

impl Limits {
    /// The most bytes of one message: four mebibytes, which holds a tool's
    /// arguments with a file of a few megabytes in them.
    pub const BYTES: usize = 4 * 1024 * 1024;
    /// The most arrays and objects open at once in one message, as `json`
    /// reads.
    pub const DEPTH: usize = 128;
    /// The most tools, the most resources, the most templates and the most
    /// prompts a server lists, each counted apart.
    pub const ENTRIES: usize = 1024;
    /// How many entries one page of a list holds.
    pub const PAGE: usize = 100;
    /// The most bytes of a tool's, a prompt's or an argument's name.
    pub const NAME: usize = 128;
    /// The most bytes of a resource's URI or a template's.
    pub const URI: usize = 2048;
    /// The most requests a session holds unanswered at once.
    pub const PENDING: usize = 64;
    /// The most messages in one batch: a few, as each may call a tool, and a
    /// server that counts its requests sees one.
    pub const BATCH: usize = 8;
    /// The most events a stream keeps to send again.
    pub const EVENTS: usize = 256;
    /// The most bytes of the events a stream keeps, together: a mebibyte.
    pub const HELD: usize = 1024 * 1024;

    /// The default limits.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: Self::BYTES,
            depth: Self::DEPTH,
            entries: Self::ENTRIES,
            page: Self::PAGE,
            name: Self::NAME,
            uri: Self::URI,
            pending: Self::PENDING,
            batch: Self::BATCH,
            events: Self::EVENTS,
            held: Self::HELD,
        }
    }

    /// The same limits, reading at most `bytes` bytes of one message.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading a message at most `depth` deep.
    #[must_use]
    pub const fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    /// The same limits, listing at most `entries` of each kind.
    #[must_use]
    pub const fn entries(mut self, entries: usize) -> Self {
        self.entries = entries;
        self
    }

    /// The same limits, with `page` entries on one page of a list. A page
    /// of none would never reach the end of a list, so it holds one.
    #[must_use]
    pub const fn page(mut self, page: usize) -> Self {
        self.page = if page == 0 { 1 } else { page };
        self
    }

    /// The same limits, taking a name of at most `name` bytes.
    #[must_use]
    pub const fn name(mut self, name: usize) -> Self {
        self.name = name;
        self
    }

    /// The same limits, taking a URI of at most `uri` bytes.
    #[must_use]
    pub const fn uri(mut self, uri: usize) -> Self {
        self.uri = uri;
        self
    }

    /// The same limits, holding at most `pending` requests unanswered.
    #[must_use]
    pub const fn pending(mut self, pending: usize) -> Self {
        self.pending = pending;
        self
    }

    /// The same limits, taking at most `batch` messages in one batch.
    #[must_use]
    pub const fn batch(mut self, batch: usize) -> Self {
        self.batch = batch;
        self
    }

    /// The same limits, keeping at most `events` events of a stream.
    #[must_use]
    pub const fn events(mut self, events: usize) -> Self {
        self.events = events;
        self
    }

    /// The same limits, keeping at most `held` bytes of a stream's events.
    #[must_use]
    pub const fn held(mut self, held: usize) -> Self {
        self.held = held;
        self
    }

    /// The most bytes of one message.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The deepest a message is read.
    #[must_use]
    pub const fn most_depth(self) -> usize {
        self.depth
    }

    /// The most entries of each kind.
    #[must_use]
    pub const fn most_entries(self) -> usize {
        self.entries
    }

    /// The entries on one page of a list.
    #[must_use]
    pub const fn most_page(self) -> usize {
        self.page
    }

    /// The most bytes of a name.
    #[must_use]
    pub const fn most_name(self) -> usize {
        self.name
    }

    /// The most bytes of a URI.
    #[must_use]
    pub const fn most_uri(self) -> usize {
        self.uri
    }

    /// The most requests held unanswered.
    #[must_use]
    pub const fn most_pending(self) -> usize {
        self.pending
    }

    /// The most messages in one batch.
    #[must_use]
    pub const fn most_batch(self) -> usize {
        self.batch
    }

    /// The most events a stream keeps.
    #[must_use]
    pub const fn most_events(self) -> usize {
        self.events
    }

    /// The most bytes of the events a stream keeps.
    #[must_use]
    pub const fn most_held(self) -> usize {
        self.held
    }

    /// The limits `lunarlight-json` reads one message within, and the
    /// arguments of a call again.
    #[must_use]
    pub const fn json(self) -> lunarlight_json::Limits {
        lunarlight_json::Limits::new()
            .bytes(self.bytes)
            .depth(self.depth)
    }
}

/// [`Limits::new`].
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_limits_are_the_constants() {
        let limits = Limits::default();
        assert_eq!(limits, Limits::new());
        assert_eq!(limits.most_bytes(), 4 * 1024 * 1024);
        assert_eq!(limits.most_depth(), 128);
        assert_eq!(limits.most_entries(), 1024);
        assert_eq!(limits.most_page(), 100);
        assert_eq!(limits.most_name(), 128);
        assert_eq!(limits.most_uri(), 2048);
        assert_eq!(limits.most_pending(), 64);
        assert_eq!(limits.most_batch(), 8);
        assert_eq!(limits.most_events(), 256);
        assert_eq!(limits.most_held(), 1024 * 1024);
    }

    #[test]
    fn each_setter_sets_its_own_bound_and_no_other() {
        let limits = Limits::new()
            .bytes(1)
            .depth(2)
            .entries(3)
            .page(4)
            .name(5)
            .uri(6)
            .pending(7)
            .batch(8)
            .events(9)
            .held(10);
        assert_eq!(
            [
                limits.most_bytes(),
                limits.most_depth(),
                limits.most_entries(),
                limits.most_page(),
                limits.most_name(),
                limits.most_uri(),
                limits.most_pending(),
                limits.most_batch(),
                limits.most_events(),
                limits.most_held(),
            ],
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
        );
    }

    #[test]
    fn a_page_of_none_holds_one() {
        assert_eq!(Limits::new().page(0).most_page(), 1);
        assert_eq!(Limits::new().page(1).most_page(), 1);
        assert_eq!(Limits::new().page(2).most_page(), 2);
    }

    #[test]
    fn a_message_is_read_within_the_bytes_and_the_depth() {
        let json = Limits::new().bytes(8).depth(1).json();
        let options = lunarlight_json::Options::new().limits(json);
        assert!(lunarlight_json::parse("[1,2,3]", &options).is_ok());
        assert!(lunarlight_json::parse("[1,2,3,4]", &options).is_err());
        assert!(lunarlight_json::parse("[[1]]", &options).is_err());
    }
}
