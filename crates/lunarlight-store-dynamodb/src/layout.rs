//! The names of a table's attributes, and how a write is held to what was
//! read, so that a table another program writes reads as it was written.

use lunarlight_store::StoreError;

/// The names of a table's attributes, and how a write is held to the value it
/// read.
///
/// The default is this crate's own: a partition key `pk`, a sort key `sk`, the
/// value in `value` and a versionstamp drawn for each write in `stamp`.
/// Another is chosen for a table that another program writes as well, and
/// every program that writes the table has to agree on it. The keys are
/// written as this crate writes them whatever their names are, and the value
/// is binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The partition key's name, a string.
    pub partition: String,
    /// The sort key's name, a string.
    pub sort: String,
    /// The name of the attribute that holds the value, as binary.
    pub value: String,
    /// How a write is held to the value it read.
    pub condition: Condition,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            partition: "pk".to_owned(),
            sort: "sk".to_owned(),
            value: "value".to_owned(),
            condition: Condition::Stamp("stamp".to_owned()),
        }
    }
}

/// How a write is held to the value it read: what its versionstamp is, and
/// which attributes the condition of the next write compares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condition {
    /// Sixteen random bytes in hexadecimal, drawn for each write, as a string
    /// in the attribute this names. The versionstamp is the text.
    Stamp(String),
    /// An epoch drawn when the item is made, as a string in `epoch`, and how
    /// many times it was written since it was, counted from 1, as a number in
    /// `count`. The versionstamp is `{epoch}.{n}`. An item that is deleted
    /// and made again draws another epoch, so no versionstamp is given out
    /// twice.
    Counted {
        /// The name of the attribute that holds the epoch.
        epoch: String,
        /// The name of the attribute that holds the count.
        count: String,
    },
}

impl Layout {
    /// The layout, where every attribute has a name, and one of its own.
    pub(crate) fn checked(self) -> Result<Self, StoreError> {
        let mut names = vec![&self.partition, &self.sort, &self.value];
        match &self.condition {
            Condition::Stamp(stamp) => names.push(stamp),
            Condition::Counted { epoch, count } => names.extend([epoch, count]),
        }
        if names.iter().any(|name| name.is_empty()) {
            return Err(StoreError::refused("the layout: an attribute has no name"));
        }
        let mut distinct = names.clone();
        distinct.sort();
        distinct.dedup();
        if distinct.len() != names.len() {
            return Err(StoreError::refused(
                "the layout: two attributes have one name",
            ));
        }
        Ok(self)
    }
}

/// The epoch and the count of the versionstamp `token`, `{epoch}.{n}`, where it
/// is one: the count is the digits after the last `.`.
pub(crate) fn counted(token: &str) -> Option<(&str, u64)> {
    let (epoch, count) = token.rsplit_once('.')?;
    let digits = !count.is_empty() && count.bytes().all(|byte| byte.is_ascii_digit());
    Some((epoch, count.parse().ok().filter(|_| digits)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counting() -> Layout {
        Layout {
            condition: Condition::Counted {
                epoch: "epoch".to_owned(),
                count: "count".to_owned(),
            },
            ..Layout::default()
        }
    }

    #[test]
    fn a_layout_names_each_attribute_once() {
        assert!(Layout::default().checked().is_ok());
        assert!(counting().checked().is_ok());
        let unnamed = Layout {
            value: String::new(),
            ..Layout::default()
        };
        let error = unnamed.checked().unwrap_err();
        assert_eq!(error.reason(), "the layout: an attribute has no name");
        let twice = Layout {
            condition: Condition::Counted {
                epoch: "e".to_owned(),
                count: "e".to_owned(),
            },
            ..Layout::default()
        };
        let error = twice.checked().unwrap_err();
        assert_eq!(error.reason(), "the layout: two attributes have one name");
        let keyed = Layout {
            sort: "pk".to_owned(),
            ..Layout::default()
        };
        assert!(keyed.checked().is_err());
        let stamped = Layout {
            condition: Condition::Stamp("value".to_owned()),
            ..Layout::default()
        };
        assert!(stamped.checked().is_err());
    }

    #[test]
    fn a_counted_versionstamp_is_its_epoch_and_its_count() {
        for (token, read) in [
            ("ab.1", Some(("ab", 1))),
            ("a.b.12", Some(("a.b", 12))),
            (".7", Some(("", 7))),
            ("ab.18446744073709551615", Some(("ab", u64::MAX))),
            ("ab.18446744073709551616", None),
            ("ab.", None),
            ("ab.+1", None),
            ("ab.-1", None),
            ("ab.1x", None),
            ("ab", None),
            ("", None),
        ] {
            assert_eq!(counted(token), read, "{token}");
        }
    }
}
