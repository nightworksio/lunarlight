//! An entity tag (RFC 9110, section 8.8.3): what a file is told from its
//! other versions by, and the tags a request names in a condition.

/// An entity tag: an opaque text, and whether it is weak, which says two
/// versions are as good as one another and not that they are the same
/// bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Tag {
    weak: bool,
    opaque: String,
}

impl Tag {
    /// `text` as one tag, whole: `"v1"`, or `W/"v1"`. Nothing where it is
    /// not written so.
    pub(super) fn read(text: &str) -> Option<Self> {
        let (tag, rest) = Self::at(text)?;
        rest.is_empty().then_some(tag)
    }

    /// The tag `text` starts with, and what follows it. Its text is
    /// printable ASCII with no `"`: what RFC 9110 lets a tag hold past
    /// ASCII is read differently by each stack, and is no tag here.
    fn at(text: &str) -> Option<(Self, &str)> {
        let (weak, quoted) = match text.strip_prefix("W/") {
            Some(quoted) => (true, quoted),
            None => (false, text),
        };
        let (opaque, rest) = quoted.strip_prefix('"')?.split_once('"')?;
        let tag = Self {
            weak,
            opaque: opaque.to_owned(),
        };
        opaque
            .bytes()
            .all(|byte| byte.is_ascii_graphic())
            .then_some((tag, rest))
    }

    /// Whether the two are the same bytes' tag: neither is weak, and they
    /// say the same (section 8.8.3.2).
    pub(super) fn strongly(&self, other: &Self) -> bool {
        !self.weak && !other.weak && self.opaque == other.opaque
    }

    /// Whether the two say the same, weak or not.
    pub(super) fn weakly(&self, other: &Self) -> bool {
        self.opaque == other.opaque
    }

    /// The tag as an `ETag` writes it.
    pub(super) fn written(&self) -> String {
        let weak = if self.weak { "W/" } else { "" };
        format!("{weak}\"{}\"", self.opaque)
    }
}

/// What an `If-Match` or an `If-None-Match` names: any version at all, or
/// the tags of some.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Listed {
    /// `*`: any version there is.
    Any,
    /// The tags, in the order written.
    Tags(Vec<Tag>),
}

impl Listed {
    /// `text` as the field writes it: `*`, or tags parted by commas, with
    /// space around each. Nothing where it is not written so, an empty
    /// member among it.
    pub(super) fn read(text: &str) -> Option<Self> {
        let text = text.trim_matches([' ', '\t']);
        if text == "*" {
            return Some(Self::Any);
        }
        let mut tags = Vec::new();
        let mut rest = text;
        loop {
            let (tag, after) = Tag::at(rest)?;
            tags.push(tag);
            let after = after.trim_start_matches([' ', '\t']);
            if after.is_empty() {
                return Some(Self::Tags(tags));
            }
            rest = after.strip_prefix(',')?.trim_start_matches([' ', '\t']);
        }
    }

    /// Whether it names the version a file is: any version, as a file that
    /// answers is one, or a tag `same` tells is the file's.
    pub(super) fn names(&self, same: impl Fn(&Tag) -> bool) -> bool {
        match self {
            Self::Any => true,
            Self::Tags(tags) => tags.iter().any(same),
        }
    }
}

#[cfg(test)]
mod tests;
