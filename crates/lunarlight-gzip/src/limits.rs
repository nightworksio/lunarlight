//! What gzip is read within.

/// What gzip is read within: how many bytes come out, how many times
/// more than went in, how many members, how many blocks that hold
/// nothing, and how long a member's name, its
/// comment and its extra field are.
///
/// A kilobyte of gzip says nothing of how much it holds, and a hostile one
/// holds a thousand times its size. Each bound is refused by a kind of its
/// own, before the bytes that break it are made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    output_bytes: u64,
    ratio: u64,
    members: usize,
    empty_blocks: usize,
    name_bytes: usize,
    comment_bytes: usize,
    extra_bytes: usize,
}

impl Limits {
    /// The most bytes read out where the caller names no other bound: a
    /// gibibyte.
    pub const OUTPUT_BYTES: u64 = 1 << 30;

    /// The most times more bytes read out than went in where the caller
    /// names no other bound. Deflate packs nothing more than 1032 times,
    /// so a bound at or above that bounds nothing.
    pub const RATIO: u64 = 512;

    /// The most members read where the caller names no other bound, of
    /// the order of [`Self::EMPTY_BLOCKS`]. A member costs at least 20
    /// bytes in and is read in time linear in them, so the bound adds
    /// little that the bytes in and out do not; it is high enough for a
    /// blocked gzip (a member for each 64 KiB), a layer packed one member
    /// for each file, and logs joined with `cat`. A caller sets any other
    /// with [`Self::members`], `usize::MAX` among them.
    pub const MEMBERS: usize = 16_384;

    /// The most blocks that hold nothing read where the caller names no
    /// other bound. A packer that flushes writes one each time, so a
    /// large file packed in parts has thousands.
    pub const EMPTY_BLOCKS: usize = 16_384;

    /// The most bytes of a member's name read past where the caller names
    /// no other bound.
    pub const NAME_BYTES: usize = 4096;

    /// The most bytes of a member's comment read past where the caller
    /// names no other bound.
    pub const COMMENT_BYTES: usize = 4096;

    /// The most bytes of a member's extra field read past where the
    /// caller names no other bound.
    pub const EXTRA_BYTES: usize = 4096;

    /// The reader's own limits, each the constant of its name.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            output_bytes: Self::OUTPUT_BYTES,
            ratio: Self::RATIO,
            members: Self::MEMBERS,
            empty_blocks: Self::EMPTY_BLOCKS,
            name_bytes: Self::NAME_BYTES,
            comment_bytes: Self::COMMENT_BYTES,
            extra_bytes: Self::EXTRA_BYTES,
        }
    }

    /// The same limits, reading out at most `most` bytes.
    #[must_use]
    pub const fn output_bytes(mut self, most: u64) -> Self {
        self.output_bytes = most;
        self
    }

    /// The same limits, reading out at most `most` times the bytes that
    /// went in.
    #[must_use]
    pub const fn ratio(mut self, most: u64) -> Self {
        self.ratio = most;
        self
    }

    /// The same limits, reading at most `most` members.
    #[must_use]
    pub const fn members(mut self, most: usize) -> Self {
        self.members = most;
        self
    }

    /// The same limits, reading at most `most` blocks that hold nothing,
    /// in all members together.
    #[must_use]
    pub const fn empty_blocks(mut self, most: usize) -> Self {
        self.empty_blocks = most;
        self
    }

    /// The same limits, reading past at most `most` bytes of a name.
    #[must_use]
    pub const fn name_bytes(mut self, most: usize) -> Self {
        self.name_bytes = most;
        self
    }

    /// The same limits, reading past at most `most` bytes of a comment.
    #[must_use]
    pub const fn comment_bytes(mut self, most: usize) -> Self {
        self.comment_bytes = most;
        self
    }

    /// The same limits, reading past at most `most` bytes of an extra
    /// field.
    #[must_use]
    pub const fn extra_bytes(mut self, most: usize) -> Self {
        self.extra_bytes = most;
        self
    }

    /// The most bytes read out.
    #[must_use]
    pub const fn most_output_bytes(self) -> u64 {
        self.output_bytes
    }

    /// The most times more bytes read out than went in.
    #[must_use]
    pub const fn most_ratio(self) -> u64 {
        self.ratio
    }

    /// The most members read.
    #[must_use]
    pub const fn most_members(self) -> usize {
        self.members
    }

    /// The most blocks that hold nothing read.
    #[must_use]
    pub const fn most_empty_blocks(self) -> usize {
        self.empty_blocks
    }

    /// The most bytes of a name read past.
    #[must_use]
    pub const fn most_name_bytes(self) -> usize {
        self.name_bytes
    }

    /// The most bytes of a comment read past.
    #[must_use]
    pub const fn most_comment_bytes(self) -> usize {
        self.comment_bytes
    }

    /// The most bytes of an extra field read past.
    #[must_use]
    pub const fn most_extra_bytes(self) -> usize {
        self.extra_bytes
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_readers_own_limits_are_the_constants_and_each_is_set_alone() {
        let own = Limits::new();
        assert_eq!(own, Limits::default());
        assert_eq!(
            (
                own.most_output_bytes(),
                own.most_ratio(),
                own.most_members()
            ),
            (1 << 30, 512, 16_384)
        );
        assert_eq!(
            (
                own.most_name_bytes(),
                own.most_comment_bytes(),
                own.most_extra_bytes()
            ),
            (4096, 4096, 4096)
        );
        let set = own
            .output_bytes(1)
            .ratio(2)
            .members(3)
            .name_bytes(4)
            .comment_bytes(5)
            .extra_bytes(6);
        assert_eq!(
            (
                set.most_output_bytes(),
                set.most_ratio(),
                set.most_members()
            ),
            (1, 2, 3)
        );
        assert_eq!(
            (
                set.most_name_bytes(),
                set.most_comment_bytes(),
                set.most_extra_bytes()
            ),
            (4, 5, 6)
        );
        assert_eq!(own.most_empty_blocks(), 16_384);
        assert_eq!(own.empty_blocks(7).most_empty_blocks(), 7);
        assert_eq!(
            own.empty_blocks(7).members(3),
            own.members(3).empty_blocks(7)
        );
        assert_eq!(own.members(3), Limits::new().members(3));
        assert_ne!(own.members(3), own);
        assert_eq!(own.members(usize::MAX).most_members(), usize::MAX);
    }
}
