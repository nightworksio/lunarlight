//! How much of a file is read.

/// How much of a `.env`, an INI, a TOML, a PHP, a JSON, an XML or a YAML
/// file is read.
///
/// A file another program owns is a stranger's text, and a reader keeps a
/// record for each of its lines, so both its bytes and its lines are
/// bounded, and each bound is checked before the work it bounds is done. A
/// file past either is refused whole, and so is an edit that would make
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    bytes: usize,
    lines: usize,
    yaml: lunarlight_yaml::Options,
}

impl Limits {
    /// The bounds a caller gets unless it sets its own: a mebibyte, and a
    /// hundred thousand lines. A file of settings kept by hand is some
    /// kilobytes, and a megabyte of nothing but line ends is a million
    /// lines, each of which a reader keeps a record of. A YAML file is held
    /// to the same bytes and lines first, and then read within
    /// `lunarlight-yaml`'s defaults.
    #[must_use]
    pub fn new() -> Self {
        Self {
            bytes: 1024 * 1024,
            lines: 100_000,
            yaml: lunarlight_yaml::Options::new(),
        }
    }

    /// The same limits, reading at most `bytes` bytes of a file.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading at most `lines` lines of a file. A file
    /// that ends in a line end has as many lines as line ends; one that
    /// does not has one more.
    #[must_use]
    pub const fn lines(mut self, lines: usize) -> Self {
        self.lines = lines;
        self
    }

    /// The same limits, reading a YAML file within `yaml` in place of
    /// `lunarlight-yaml`'s defaults: its own bounds, which count what its
    /// aliases expand to, asked once the file is within its bytes and its
    /// lines.
    #[must_use]
    pub const fn yaml(mut self, yaml: lunarlight_yaml::Options) -> Self {
        self.yaml = yaml;
        self
    }

    /// The most bytes of a file that are read.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most lines of a file that are read.
    #[must_use]
    pub const fn most_lines(self) -> usize {
        self.lines
    }

    /// What a YAML file is read within.
    #[must_use]
    pub const fn yaml_options(&self) -> &lunarlight_yaml::Options {
        &self.yaml
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

/// The bytes and the lines a TOML file is read within, as `lunarlight-toml`
/// holds them: so [`Toml::read`](crate::Toml::read) takes these limits as
/// every other reader here does.
impl From<Limits> for lunarlight_toml::Limits {
    fn from(limits: Limits) -> Self {
        Self::new().bytes(limits.bytes).lines(limits.lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_a_mebibyte_and_a_hundred_thousand_lines() {
        let limits = Limits::new();
        assert_eq!(
            (limits.most_bytes(), limits.most_lines()),
            (1_048_576, 100_000)
        );
        assert_eq!(limits, Limits::default());
        assert_eq!(limits.yaml_options(), &lunarlight_yaml::Options::new());
        let yaml = lunarlight_yaml::Options::new().values(7);
        let set = limits.bytes(3).lines(2).yaml(yaml);
        assert_eq!(
            (set.most_bytes(), set.most_lines(), set.yaml_options()),
            (3, 2, &yaml)
        );
        let toml = lunarlight_toml::Limits::from(set);
        assert_eq!((toml.most_bytes(), toml.most_lines()), (3, 2));
        assert_eq!(
            lunarlight_toml::Limits::from(limits),
            lunarlight_toml::Limits::new()
        );
    }
}
