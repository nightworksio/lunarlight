//! How far the reader goes for a text.

/// The most a reader takes on: how many bytes, and how deep.
///
/// The bytes bound the text, and they bound what its values say too: a
/// text whose values, each alias counted as the value it names, say more
/// than this many bytes is refused, so no text reads as more than a text of
/// the same limit could write out in full. The depth is the most sequences
/// and mappings within each other, aliases followed: `{}` is one deep,
/// `[{}]` two, and `1` none. Nothing here recurses, so the depth does not
/// guard this crate's stack; it is there because the code that takes a
/// value from here may recurse over it.
///
/// By default 1 MiB, nested 64 deep. A file of settings or a workflow kept
/// by hand is some tens of kilobytes, and nothing written by a person nests
/// 64 deep.
pub type Limits = lunarlight_lines::Limits<{ 1024 * 1024 }, 64>;

/// What a text is read within.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub(crate) limits: Limits,
    pub(crate) values: usize,
    pub(crate) tags: bool,
    pub(crate) merge_keys: MergeKeys,
    pub(crate) quoting: Quoting,
}

impl Options {
    /// The most values a text holds by default, each alias counted as the
    /// value it names.
    ///
    /// The densest megabyte without an alias, `[a,a,a,…]`, holds half a
    /// million, and no file kept by hand comes near a hundred thousand. A
    /// text that passes it is nearly always one whose aliases multiply.
    pub const VALUES: usize = 100_000;

    /// The default [`Limits`], and [`VALUES`](Self::VALUES) values.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// With `limits` in place of the default ones.
    #[must_use]
    pub const fn limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// Whether a tagged scalar is read, off by default.
    ///
    /// A file of settings may name a value it keeps elsewhere by a tag
    /// that its own program reads, as `password: !secret db_password` does.
    /// With tags taken, such a scalar is read as text, kept with its tag as
    /// written, which [`Node::tag`](crate::Node::tag) answers, so the file
    /// is read and its other values edited. A tag is not followed: `!!int
    /// 5` is the text `5`. A tag on a sequence or a mapping is refused
    /// still, as a tag is where they are not taken.
    #[must_use]
    pub const fn tags(self, take: bool) -> Self {
        Self { tags: take, ..self }
    }

    /// What a plain `<<` key is, refused by default.
    ///
    /// A reader of the core schema alone, with no merge type, reads `<<` as
    /// the key it is written as, and a file written for one, such as a
    /// GitHub Actions workflow whose `env` has a key `<<`, is read here as
    /// it is there with [`MergeKeys::Plain`].
    #[must_use]
    pub const fn merge_keys(self, merge_keys: MergeKeys) -> Self {
        Self { merge_keys, ..self }
    }

    /// Which readers a text an [edit](crate::edit) writes is quoted for,
    /// those of the core schema by default.
    ///
    /// It says nothing of how a text is read: with [`Quoting::Yaml11`], `no`
    /// written plainly is text here still, and an edit writes `'no'`.
    #[must_use]
    pub const fn quoting(self, quoting: Quoting) -> Self {
        Self { quoting, ..self }
    }

    /// With at most `most` values, each alias counted as the value it
    /// names: every scalar, sequence, mapping and key is one.
    ///
    /// This is the bound that refuses a text whose aliases multiply, where
    /// ten lines of ten aliases each name ten thousand million values. Such
    /// a text is small and shallow, and it is read in the time and the
    /// memory its own bytes take, because an alias is read as the value it
    /// names and never copied. What it would cost is the walk of whatever
    /// takes the value next, and this is what bounds that walk.
    #[must_use]
    pub const fn values(self, most: usize) -> Self {
        Self {
            values: most,
            ..self
        }
    }
}

impl Default for Options {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            values: Self::VALUES,
            tags: false,
            merge_keys: MergeKeys::Refused,
            quoting: Quoting::Core,
        }
    }
}

/// What a plain `<<` key is, which [`Options::merge_keys`] sets.
///
/// In YAML 1.1 a key `<<` merges the members of the mappings its value
/// names into the mapping it is a key of. The core schema of YAML 1.2 has
/// no such type, so to a reader of it alone `<<` is a key like any other,
/// and a reader that merges and one that does not give the same text two
/// meanings. Written in quotes, `"<<"` is the key `<<` whichever this is.
///
/// Nothing here merges. Readers that merge answer differently which of two
/// merged mappings wins, whether a merged mapping's own `<<` is followed,
/// and whether a key written beside `<<` may repeat a merged one; and a
/// member merged in is written somewhere else, so no edit could change it
/// where it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MergeKeys {
    /// Refused as [`Kind::MergeKey`](crate::Kind::MergeKey), so a text
    /// whose writer meant a merge is never read as something it does not
    /// say. The default.
    #[default]
    Refused,
    /// Read as the key it is written as, the text `<<`, with its value as
    /// that key's and nothing merged: a key twice in one mapping still,
    /// written plainly or in quotes.
    Plain,
}

impl MergeKeys {
    /// Every way a plain `<<` key is read.
    pub const ALL: [Self; 2] = [Self::Refused, Self::Plain];

    /// Its name, in `snake_case`, as a vector and every language write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refused => "refused",
            Self::Plain => "plain",
        }
    }
}

// `MergeKeys::named`, the way a setting written as text names, and
// `MergeKeys::nearest`, the one a misspelt name most likely meant.
lunarlight_named::named!(MergeKeys);

/// Which readers a text an [edit](crate::edit) writes is quoted for, which
/// [`Options::quoting`] sets.
///
/// Many programs still read YAML 1.1, whose types take more words and forms
/// than the core schema of YAML 1.2: `title: no` is false to one, and
/// `at: 1:30` ninety. A file such a program reads is edited with
/// [`Yaml11`](Self::Yaml11), so that a text is the same text to both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Quoting {
    /// Quoted where the core schema of YAML 1.2 reads anything but text.
    /// The default.
    #[default]
    Core,
    /// Quoted where YAML 1.1 reads anything but text as well, by the
    /// definitions of its types at <https://yaml.org/type/>:
    ///
    /// - a boolean: `y`, `yes`, `n`, `no`, `on` and `off`, in any case;
    /// - an integer: `0b101`, `-0x1f`, `1_000`, and `1:30` in base 60;
    /// - a float: `1_000.5`, `1:30.5`, and any digits and points after a
    ///   point, `1.2.3` and `.` among them;
    /// - a date and a time: `2001-12-14`, `2001-12-14 21:59:43.10 -5`;
    /// - the merge key `<<` and the default value `=`.
    ///
    /// Where readers of YAML 1.1 differ on a form, such as `nO`, `01:30`
    /// or `08_9`, it is quoted: a quoted text is that text to all of them.
    Yaml11,
}

impl Quoting {
    /// Every choice of readers.
    pub const ALL: [Self; 2] = [Self::Core, Self::Yaml11];

    /// Its name, in `snake_case`, as a vector and every language write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Yaml11 => "yaml_1_1",
        }
    }
}

// `Quoting::named` and `Quoting::nearest`, as for `MergeKeys`.
lunarlight_named::named!(Quoting);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_a_mebibyte_sixty_four_deep_and_a_hundred_thousand_values() {
        let options = Options::new();
        assert_eq!(options.limits.most_bytes(), 1_048_576);
        assert_eq!(options.limits.most_depth(), 64);
        assert_eq!(options.values, 100_000);
        assert!(!options.tags, "tags are refused unless they are taken");
        assert!(options.tags(true).tags);
        assert_eq!(
            options.merge_keys,
            MergeKeys::Refused,
            "a merge key is refused"
        );
        assert_eq!(MergeKeys::default(), MergeKeys::Refused);
        assert_eq!(options.quoting, Quoting::Core);
        assert_eq!(Quoting::default(), Quoting::Core);
        assert_eq!(Options::VALUES, 100_000);
        assert_eq!(options, Options::default());
    }

    #[test]
    fn each_setter_changes_its_own_bound_and_no_other() {
        let options = Options::new().limits(Limits::default().bytes(10).depth(2));
        assert_eq!(
            (options.limits.most_bytes(), options.limits.most_depth()),
            (10, 2),
            "the limits are the ones set"
        );
        assert_eq!(options.values, Options::VALUES);
        let options = options.values(7);
        assert_eq!(options.values, 7);
        assert_eq!(options.limits, Limits::default().bytes(10).depth(2));
        let options = options.merge_keys(MergeKeys::Plain);
        assert_eq!(options.merge_keys, MergeKeys::Plain);
        assert_eq!((options.values, options.tags), (7, false));
        assert_eq!(options.limits, Limits::default().bytes(10).depth(2));
        assert!(options.tags(true).merge_keys(MergeKeys::Refused).tags);
        let quoted = options.quoting(Quoting::Yaml11);
        assert_eq!(quoted.quoting, Quoting::Yaml11);
        assert_eq!(quoted.quoting(Quoting::Core), options);
    }

    #[test]
    fn a_way_of_reading_merge_keys_is_found_by_its_name() {
        assert_eq!(MergeKeys::ALL.map(MergeKeys::name), ["refused", "plain"]);
        for merge_keys in MergeKeys::ALL {
            assert_eq!(MergeKeys::named(merge_keys.name()), Some(merge_keys));
        }
        assert_eq!(MergeKeys::named("Plain"), None);
        assert_eq!(MergeKeys::named("merged"), None);
        assert_eq!(MergeKeys::nearest("plan"), Some(MergeKeys::Plain));
        assert_eq!(MergeKeys::nearest("refuse"), Some(MergeKeys::Refused));
    }

    #[test]
    fn the_readers_quoted_for_are_found_by_name() {
        assert_eq!(Quoting::ALL.map(Quoting::name), ["core", "yaml_1_1"]);
        for quoting in Quoting::ALL {
            assert_eq!(Quoting::named(quoting.name()), Some(quoting));
        }
        assert_eq!(Quoting::named("1.1"), None);
        assert_eq!(Quoting::nearest("yaml_1_2"), Some(Quoting::Yaml11));
    }
}
