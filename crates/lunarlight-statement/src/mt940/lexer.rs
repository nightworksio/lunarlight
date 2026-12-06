//! Cutting an MT940 file into its fields.
//!
//! A field opens on a line that starts with its tag between colons,
//! `:61:`, and runs over the lines that follow until the next tag or the
//! `-` that ends a message. Some exporters wrap each message in the SWIFT
//! envelope, `{1:…}{2:…}{4:` before it and `-}` after, and some do not.

use crate::ceiling::Ceilings;
use crate::error::Error;

/// One field of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Field {
    /// The tag between the colons: `20`, `60F`, `61`.
    pub tag: String,
    /// What follows the tag, with its continuation lines after a newline
    /// each.
    pub content: String,
    /// The line the field opens on.
    pub line: usize,
}

/// The tag and the rest of a line that opens a field: two digits and at
/// most one capital letter between colons, at the very start.
fn opening(line: &str) -> Option<(&str, &str)> {
    let (tag, rest) = line.strip_prefix(':')?.split_once(':')?;
    let (digits, letter) = tag.split_at_checked(2)?;
    let numbered = digits.bytes().all(|byte| byte.is_ascii_digit());
    let lettered = matches!(letter.as_bytes(), [] | [b'A'..=b'Z']);
    (numbered && lettered).then_some((tag, rest))
}

/// Every field of `text`, in the order of the file.
///
/// The ceilings on line length, line count and field length are held
/// here, so a file of one endless line or of nothing but continuation
/// lines is refused before anything is built from it.
pub(crate) fn fields(text: &str, ceilings: &Ceilings) -> Result<Vec<Field>, Error> {
    let mut found = Vec::new();
    let mut open: Option<Field> = None;
    for (index, raw) in text.lines().enumerate() {
        // Fewer lines than bytes, so one more is never past `usize`.
        let number = index.saturating_add(1);
        ceilings.admit_line(number, raw)?;
        // Block 4 of the envelope holds the message, and its first field
        // may share the line with the block's opening.
        let (enveloped, line) = match raw.rsplit_once("{4:") {
            Some((_, after)) => (true, after),
            None => (false, raw),
        };
        let ends = enveloped || line == "-" || line.starts_with("-}");
        if let Some((tag, rest)) = opening(line) {
            found.extend(open.replace(Field {
                tag: tag.to_owned(),
                content: rest.to_owned(),
                line: number,
            }));
        } else if ends {
            found.extend(open.take());
        } else if let Some(field) = &mut open {
            field.content.push('\n');
            field.content.push_str(line);
        }
        if open
            .as_ref()
            .is_some_and(|field| field.content.len() > ceilings.field)
        {
            return Err(Error::FieldTooLong {
                line: number,
                limit: ceilings.field,
            });
        }
    }
    found.extend(open);
    for field in &mut found {
        field
            .content
            .truncate(field.content.trim_end_matches(['\r', '\n']).len());
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(text: &str) -> Vec<(String, String)> {
        let fields = fields(text, &Ceilings::default()).unwrap();
        fields
            .into_iter()
            .map(|field| (field.tag, field.content))
            .collect()
    }

    fn pair(tag: &str, content: &str) -> (String, String) {
        (tag.to_owned(), content.to_owned())
    }

    #[test]
    fn each_tag_line_opens_a_field_numbered_by_its_line() {
        let read = fields(":20:REF\n:25:ACCOUNT\n:28C:1/1\n", &Ceilings::default()).unwrap();
        assert_eq!(
            read,
            vec![
                Field {
                    tag: "20".to_owned(),
                    content: "REF".to_owned(),
                    line: 1
                },
                Field {
                    tag: "25".to_owned(),
                    content: "ACCOUNT".to_owned(),
                    line: 2
                },
                Field {
                    tag: "28C".to_owned(),
                    content: "1/1".to_owned(),
                    line: 3
                },
            ]
        );
    }

    #[test]
    fn a_line_without_a_tag_continues_the_field_above_it() {
        assert_eq!(
            pairs(":86:first\nsecond\n\nfourth\n\n:62F:x"),
            vec![pair("86", "first\nsecond\n\nfourth"), pair("62F", "x")]
        );
    }

    #[test]
    fn a_line_before_any_field_belongs_to_none() {
        assert_eq!(pairs("stray\n:20:REF"), vec![pair("20", "REF")]);
    }

    #[test]
    fn carriage_returns_are_not_part_of_a_field() {
        assert_eq!(
            pairs(":20:REF\r\n:86:one\r\ntwo\r\n-\r\n"),
            vec![pair("20", "REF"), pair("86", "one\ntwo")]
        );
    }

    #[test]
    fn the_lone_dash_ends_a_message_and_what_follows_it_belongs_to_no_field() {
        assert_eq!(
            pairs(":20:A\n-\nstray\n:20:B\n-"),
            vec![pair("20", "A"), pair("20", "B")]
        );
    }

    #[test]
    fn the_last_field_is_kept_without_a_dash_after_it() {
        assert_eq!(
            pairs(":20:A\n:25:B"),
            vec![pair("20", "A"), pair("25", "B")]
        );
    }

    #[test]
    fn the_swift_envelope_is_not_part_of_any_field() {
        let wrapped = "{1:F01LUNANL2AXXXX0000000000}{2:I940LUNANL2AXXXXN}{4:\n:20:A\n:25:B\n-}";
        assert_eq!(pairs(wrapped), vec![pair("20", "A"), pair("25", "B")]);
        let shared = "{1:F01X}{4::20:A\n:25:B\n-}{5:{CHK:0}}\n{1:F01X}{2:I940X}{4:\n:20:C\n-\n}";
        assert_eq!(
            pairs(shared),
            vec![pair("20", "A"), pair("25", "B"), pair("20", "C")]
        );
    }

    #[test]
    fn a_tag_is_two_digits_and_at_most_one_capital_between_colons() {
        assert_eq!(opening(":61:x"), Some(("61", "x")));
        assert_eq!(opening(":60F:"), Some(("60F", "")));
        assert_eq!(opening(":6:x"), None);
        assert_eq!(opening(":60f:x"), None);
        assert_eq!(opening(":60FF:x"), None);
        assert_eq!(opening(":AB:x"), None);
        assert_eq!(opening("61:x"), None);
        assert_eq!(opening(":61"), None);
        assert_eq!(opening(" :61:x"), None);
        assert_eq!(opening(":é:x"), None);
    }

    #[test]
    fn a_file_is_refused_past_its_line_count() {
        let ceilings = Ceilings {
            lines: 2,
            ..Ceilings::default()
        };
        assert_eq!(fields("\n\n", &ceilings), Ok(Vec::new()));
        assert_eq!(
            fields("\n\n\n", &ceilings),
            Err(Error::TooManyLines { limit: 2 })
        );
    }

    #[test]
    fn a_line_is_refused_past_its_length() {
        let ceilings = Ceilings {
            line: 8,
            ..Ceilings::default()
        };
        assert_eq!(fields(":20:abcd", &ceilings).map(|read| read.len()), Ok(1));
        assert_eq!(
            fields(":20:A\n:20:abcde", &ceilings),
            Err(Error::LineTooLong { line: 2, limit: 8 })
        );
    }

    #[test]
    fn a_field_is_refused_once_its_continuation_lines_pass_the_ceiling() {
        let ceilings = Ceilings {
            field: 5,
            ..Ceilings::default()
        };
        assert_eq!(
            pairs_of(":86:ab\ncd", &ceilings),
            Ok(vec![pair("86", "ab\ncd")])
        );
        assert_eq!(
            fields(":86:ab\ncd\ne", &ceilings),
            Err(Error::FieldTooLong { line: 3, limit: 5 })
        );
        assert_eq!(
            fields(":20:A\n:86:abcdef", &ceilings),
            Err(Error::FieldTooLong { line: 2, limit: 5 })
        );
    }

    fn pairs_of(text: &str, ceilings: &Ceilings) -> Result<Vec<(String, String)>, Error> {
        let fields = fields(text, ceilings)?;
        Ok(fields
            .into_iter()
            .map(|field| (field.tag, field.content))
            .collect())
    }
}
