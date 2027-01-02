//! Where in a file a finding points.

use std::fmt;
use std::num::NonZeroU32;

use lunarlight_lines::Position;
use serde::Serialize;

/// Where in a file a finding points: the file, and the line and column in
/// it where the check knows them.
///
/// A finding about a file is repaired in that file, and a reader who is
/// told where goes there. On a GitHub Actions run the annotation is shown
/// on that line of the change under review.
///
/// # The file is written from the root
///
/// The file is written from the root of what the doctor looks at (the
/// repository, the project's directory), with `/` between its parts:
/// `config/app.toml`, never `/home/someone/project/config/app.toml`. An
/// absolute path names a machine and often a person, a report is published
/// and compared between machines, and an annotation is placed by the path
/// from the repository's root and by no other. What the root is belongs to
/// the doctor, so a check strips it from a path before it reports one.
///
/// Every constructor writes a `\` of the file as `/`, so a path a check
/// made on Windows is the same path in the report. A file that is still not
/// written from the root, one that starts with `/` or a drive such as `C:`,
/// or that climbs out of it by a `..` part ([`is_within_root`](Self::is_within_root)),
/// is kept as it is in the text and the JSON report, where a person reads
/// it, and the renderers for a CI place its finding as they place one that
/// points at no file: no annotation, SARIF result or Code Quality issue
/// publishes a home directory, or is put where nothing is shown.
///
/// # Lines and columns count from one
///
/// As an editor shows them and as an annotation takes them. Zero is not a
/// line, so a line of zero is taken to mean that the line is not known,
/// and the location is then the file as a whole; a column of zero is taken
/// the same way. A column is only given with its line, which is why there
/// is one constructor for each of the three shapes and no way to set a
/// column alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(
    test,
    schemars(
        description = "Where in a file a finding points.",
        transform = crate::schema::every_key
    )
)]
pub struct Location {
    /// The file, as a path from the root of what the doctor looks at, with
    /// `/` between its parts.
    file: String,
    /// The line in the file, counted from one. Null where the finding is
    /// about the file as a whole.
    line: Option<NonZeroU32>,
    /// The column in the line, counted from one. Null where the finding is
    /// about the whole line, and always null where `line` is.
    column: Option<NonZeroU32>,
}

impl Location {
    /// The file as a whole.
    #[must_use]
    pub fn in_file(file: impl Into<String>) -> Self {
        Self {
            file: slashed(file.into()),
            line: None,
            column: None,
        }
    }

    /// The line `line` of the file, counted from one. With a line of zero
    /// it is the file as a whole.
    #[must_use]
    pub fn at_line(file: impl Into<String>, line: u32) -> Self {
        Self::at_column(file, line, 0)
    }

    /// The column `column` of the line `line` of the file, both counted
    /// from one. With a column of zero it is the whole line, and with a
    /// line of zero it is the file as a whole, whatever the column.
    #[must_use]
    pub fn at_column(file: impl Into<String>, line: u32, column: u32) -> Self {
        let line = NonZeroU32::new(line);
        Self {
            file: slashed(file.into()),
            line,
            column: line.and(NonZeroU32::new(column)),
        }
    }

    /// The place `position` names in the file, as a check that knows the
    /// byte it means finds it with `lunarlight_lines::Lines`.
    ///
    /// The column is in the unit the position was counted in. A person
    /// reads it, and so does an editor that opens `file:line:column`, and
    /// both count characters, so a check counts it with
    /// `lunarlight_lines::Unit::Char`. A line or a column beyond `u32::MAX`
    /// is written as `u32::MAX`, as far along as a location goes.
    #[must_use]
    pub fn at_position(file: impl Into<String>, position: Position) -> Self {
        let most = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
        Self::at_column(file, most(position.line), most(position.column))
    }

    /// The file, as a path from the root of what the doctor looks at.
    #[must_use]
    pub fn file(&self) -> &str {
        &self.file
    }

    /// Whether the file is written from the root: it starts with no `/` and
    /// no drive, such as `C:`, and has no `..` part that climbs out of it.
    /// The renderers for a CI place a finding at a file only where it is.
    #[must_use]
    pub fn is_within_root(&self) -> bool {
        let file = self.file.as_str();
        let drive = matches!(file.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic());
        !file.starts_with('/') && !drive && !file.split('/').any(|part| part == "..")
    }

    /// The line, where the location has one.
    #[must_use]
    pub fn line(&self) -> Option<u32> {
        self.line.map(NonZeroU32::get)
    }

    /// The column, where the location has one.
    #[must_use]
    pub fn column(&self) -> Option<u32> {
        self.column.map(NonZeroU32::get)
    }
}

/// `file` with each `\\` written as `/`.
fn slashed(file: String) -> String {
    if file.contains('\\') {
        file.replace('\\', "/")
    } else {
        file
    }
}

/// The place a position names in a file, as [`Location::at_position`]
/// makes it: a reader that holds a file and a `lunarlight_lines::Position`,
/// such as the location of a fact about source code, converts with `into`.
impl<F: Into<String>> From<(F, Position)> for Location {
    fn from((file, position): (F, Position)) -> Self {
        Self::at_position(file, position)
    }
}

/// The location as a compiler writes one and an editor opens one:
/// `config/app.toml`, `config/app.toml:3` or `config/app.toml:3:7`.
impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.file)?;
        if let Some(line) = self.line {
            write!(f, ":{line}")?;
        }
        if let Some(column) = self.column {
            write!(f, ":{column}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_location_is_a_file_a_line_in_it_or_a_column_in_the_line() {
        let file = Location::in_file("config/app.toml");
        assert_eq!(
            (file.file(), file.line(), file.column()),
            ("config/app.toml", None, None)
        );
        let line = Location::at_line(String::from("config/app.toml"), 3);
        assert_eq!(
            (line.file(), line.line(), line.column()),
            ("config/app.toml", Some(3), None)
        );
        let column = Location::at_column("config/app.toml", 3, 7);
        assert_eq!(
            (column.file(), column.line(), column.column()),
            ("config/app.toml", Some(3), Some(7))
        );
    }

    #[test]
    fn a_location_is_the_place_a_position_names() {
        let lines = lunarlight_lines::Lines::new("[app]\nname = \"é\"\n");
        let at = lines.text().find('é').unwrap();
        let position = lines.position(at, lunarlight_lines::Unit::Char).unwrap();
        assert_eq!(
            Location::at_position("app.toml", position),
            Location::at_column("app.toml", 2, 9)
        );
        let far = Position::new(usize::MAX, usize::MAX);
        assert_eq!(
            Location::at_position("a", far),
            Location::at_column("a", u32::MAX, u32::MAX)
        );
        let max = Position::new(u32::MAX as usize, u32::MAX as usize);
        assert_eq!(
            Location::at_position("a", max),
            Location::at_column("a", u32::MAX, u32::MAX)
        );
        assert_eq!(
            Location::at_position("a", Position::new(0, 3)),
            Location::in_file("a")
        );
        assert_eq!(
            Location::at_position("a", Position::new(3, 0)),
            Location::at_line("a", 3)
        );
    }

    #[test]
    fn a_file_and_a_position_convert_into_the_place_it_names() {
        let position = Position::new(2, 9);
        let location: Location = ("app.toml", position).into();
        assert_eq!(location, Location::at_column("app.toml", 2, 9));
        let owned = Location::from((String::from("app.toml"), Position::new(4, 0)));
        assert_eq!(owned, Location::at_line("app.toml", 4));
    }

    #[test]
    fn zero_is_no_line_and_no_column() {
        assert_eq!(Location::at_line("a", 0), Location::in_file("a"));
        assert_eq!(Location::at_column("a", 0, 0), Location::in_file("a"));
        assert_eq!(Location::at_column("a", 0, 7), Location::in_file("a"));
        assert_eq!(Location::at_column("a", 3, 0), Location::at_line("a", 3));
        assert_ne!(Location::at_column("a", 3, 1), Location::at_line("a", 3));
        assert_ne!(Location::at_line("a", 1), Location::in_file("a"));
    }

    #[test]
    fn a_backslash_between_the_parts_of_a_file_is_a_slash() {
        let file = String::from("config\\app.toml");
        assert_eq!(Location::in_file(&*file).file(), "config/app.toml");
        assert_eq!(Location::at_line(&*file, 3).file(), "config/app.toml");
        assert_eq!(Location::at_column(file, 3, 7).file(), "config/app.toml");
        assert_eq!(
            Location::at_position("a\\b\\c", Position::new(1, 1)).file(),
            "a/b/c"
        );
        assert_eq!(Location::in_file("a/b").file(), "a/b");
    }

    #[test]
    fn a_file_is_within_the_root_unless_it_is_absolute_or_climbs_out() {
        for file in [
            "app.toml",
            "config/app.toml",
            "",
            "a..b/c.toml",
            "a/.../b",
            "./a",
            "ab:c",
            "1:/a",
            "é:/a",
        ] {
            assert!(Location::in_file(file).is_within_root(), "{file}");
        }
        for file in [
            "/home/someone/app.toml",
            "/",
            "C:/work/app.toml",
            "c:app.toml",
            "C:\\work\\app.toml",
            "\\\\server\\share\\app.toml",
            "..",
            "../app.toml",
            "config/../../app.toml",
            "config/..",
        ] {
            assert!(!Location::at_line(file, 3).is_within_root(), "{file}");
        }
    }

    #[test]
    fn a_location_is_shown_as_an_editor_opens_one() {
        assert_eq!(Location::in_file("app.toml").to_string(), "app.toml");
        assert_eq!(Location::at_line("app.toml", 3).to_string(), "app.toml:3");
        assert_eq!(
            Location::at_column("app.toml", 3, 7).to_string(),
            "app.toml:3:7"
        );
        assert_eq!(
            Location::at_column("app.toml", u32::MAX, 1).to_string(),
            "app.toml:4294967295:1"
        );
    }

    #[test]
    fn a_location_is_written_as_json_with_every_key_present() {
        assert_eq!(
            serde_json::to_value(Location::in_file("app.toml")).unwrap(),
            json!({ "file": "app.toml", "line": null, "column": null })
        );
        assert_eq!(
            serde_json::to_value(Location::at_line("app.toml", 3)).unwrap(),
            json!({ "file": "app.toml", "line": 3, "column": null })
        );
        assert_eq!(
            serde_json::to_value(Location::at_column("app.toml", 3, 7)).unwrap(),
            json!({ "file": "app.toml", "line": 3, "column": 7 })
        );
    }
}
