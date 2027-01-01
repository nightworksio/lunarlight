//! `Lunarlight\Doctor\Check`, one check and what it found, with the
//! `Location` it points at and the `Evidence` it saw.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};

use super::{Status, text};
use crate::number::count;
use crate::php;
use crate::secret::SecretText;

/// Where a finding points: a file, its line and its column, each from 1.
/// With no line it is the file as a whole, and with no column the whole
/// line.
#[php_class]
#[php(name = "Lunarlight\\Doctor\\Location")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Location {
    file: String,
    line: Option<u32>,
    column: Option<u32>,
}

#[php_impl]
impl Location {
    /// The place `line` and `column` of `file`. A line of 0 is the file as
    /// a whole, and a column of 0 the whole line, as leaving each out is.
    ///
    /// # Errors
    ///
    /// A `ValueError` where a line or a column is below 0 or past what 32
    /// bits hold.
    pub fn __construct(
        file: BinarySlice<u8>,
        line: Option<i64>,
        column: Option<i64>,
    ) -> Result<Self, PhpException> {
        Ok(Self {
            file: text(file),
            line: line.map(|line| count(line, "a line")).transpose()?,
            column: column.map(|column| count(column, "a column")).transpose()?,
        })
    }

    /// The file.
    #[php(getter)]
    pub fn get_file(&self) -> String {
        self.file.clone()
    }

    /// Its line, where it points at one.
    #[php(getter)]
    pub fn get_line(&self) -> Option<i64> {
        self.line.map(i64::from)
    }

    /// The column of the line, where it points at one.
    #[php(getter)]
    pub fn get_column(&self) -> Option<i64> {
        self.column.map(i64::from)
    }
}

/// One thing a check saw: its name, and its value where it was handed over.
/// The value may be a credential, or hold one, so it is behind `value()`,
/// and a dump shows it with each secret in it redacted.
#[php_class]
#[php(name = "Lunarlight\\Doctor\\Evidence")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Evidence {
    name: String,
    value: Option<lunarlight_secret::SecretText>,
}

#[php_impl]
impl Evidence {
    /// What was seen under `name`: `value`, a text, a `Secret` or a
    /// `SecretText`, or nothing where it is withheld, which the report says.
    /// A text is held as plain and shown as it is, so a credential is
    /// handed over as a `Secret`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `value` is none of those, and a `ValueError`
    /// where a `Secret` is not UTF-8.
    #[php(sensitive(value))]
    pub fn __construct(name: BinarySlice<u8>, value: Option<&Zval>) -> Result<Self, PhpException> {
        let value = value.filter(|value| !value.is_null()).map(|value| {
            // A text is read as every other of a report is, and a secret is
            // refused where it is no text.
            let plain = php::bytes(value).map(String::from_utf8_lossy);
            let plain = plain.map(lunarlight_secret::SecretText::plain);
            plain.map_or_else(|| SecretText::of(value).map(|text| text.0), Ok)
        });
        Ok(Self {
            name: text(name),
            value: value.transpose()?,
        })
    }

    /// What it is called.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.name.clone()
    }

    /// Its value, or nothing where it was never handed over.
    pub fn value(&self) -> Option<SecretText> {
        self.value.clone().map(SecretText)
    }

    /// What a dump shows of it: its name, and its value with each secret
    /// redacted.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("name", self.name.as_str())?;
        let value = self.value.as_ref();
        shown.insert("value", value.map(lunarlight_secret::SecretText::redacted))?;
        Ok(shown)
    }
}

/// One check, and what it found. A check that warns or fails says what it
/// means and what to do, since a problem that does not say what to do is a
/// dead end; one written as sentences says all three in `$what` and leaves
/// the other two out.
#[php_class]
#[php(name = "Lunarlight\\Doctor\\Check")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Check {
    id: String,
    title: String,
    status: Status,
    what: String,
    means: Option<String>,
    todo: Option<String>,
    location: Option<Location>,
    evidence: Vec<Evidence>,
    said: Option<String>,
}

#[php_impl]
impl Check {
    /// The check `id`, titled `title`, which came out as `status`: `what`
    /// it found, what that `means` and what `todo` about it.
    ///
    /// `said` is the JSON text of the messages its sentences are said by, each
    /// an `id` and its `arguments` under `title`, `what`, `means` or `todo`. A
    /// report writes them in its JSON, for a reader that has their catalog, and
    /// refuses what is no such object.
    pub fn __construct(
        id: BinarySlice<u8>,
        title: BinarySlice<u8>,
        status: Status,
        what: BinarySlice<u8>,
        means: Option<BinarySlice<u8>>,
        todo: Option<BinarySlice<u8>>,
        said: Option<BinarySlice<u8>>,
    ) -> Self {
        Self {
            id: text(id),
            title: text(title),
            status,
            what: text(what),
            means: means.map(text),
            todo: todo.map(text),
            location: None,
            evidence: Vec::new(),
            said: said.map(text),
        }
    }

    /// The same check, pointing at `location`, in place of where it pointed
    /// before.
    pub fn at(&self, location: &Location) -> Self {
        Self {
            location: Some(location.clone()),
            ..self.clone()
        }
    }

    /// The same check, which saw `evidence` after what it saw before.
    pub fn with(&self, evidence: &Evidence) -> Self {
        let mut check = self.clone();
        check.evidence.push(evidence.clone());
        check
    }

    /// What names the check, the same in every run.
    #[php(getter)]
    pub fn get_id(&self) -> String {
        self.id.clone()
    }

    /// What is checked, in a few words.
    #[php(getter)]
    pub fn get_title(&self) -> String {
        self.title.clone()
    }

    /// How it came out.
    #[php(getter)]
    pub fn get_status(&self) -> Status {
        self.status
    }

    /// What it found.
    #[php(getter)]
    pub fn get_what(&self) -> String {
        self.what.clone()
    }

    /// What that means, where it says so apart.
    #[php(getter)]
    pub fn get_means(&self) -> Option<String> {
        self.means.clone()
    }

    /// What to do about it, where it says so apart.
    #[php(getter)]
    pub fn get_todo(&self) -> Option<String> {
        self.todo.clone()
    }

    /// The JSON text of the messages its sentences are said by, where it was
    /// handed them.
    #[php(getter)]
    pub fn get_said(&self) -> Option<String> {
        self.said.clone()
    }

    /// Where it points, where it points at a file.
    #[php(getter)]
    pub fn get_location(&self) -> Option<Location> {
        self.location.clone()
    }

    /// What it saw, in the order it saw it.
    pub fn evidence(&self) -> Vec<Evidence> {
        self.evidence.clone()
    }
}

impl Check {
    /// Its id, its title and what it found, as the crate's report is
    /// handed them.
    pub(super) fn finding(&self) -> (String, String, lunarlight_doctor::Finding) {
        let status = match self.status {
            Status::Fail => lunarlight_doctor::Status::Fail,
            Status::Warn => lunarlight_doctor::Status::Warn,
            Status::Ok => lunarlight_doctor::Status::Ok,
            Status::Skip => lunarlight_doctor::Status::Skip,
        };
        let mut finding = lunarlight_doctor::Finding::said(status, self.what.clone());
        if let Some(means) = &self.means {
            finding = finding.with_means(means.clone());
        }
        if let Some(todo) = &self.todo {
            finding = finding.with_todo(todo.clone());
        }
        if let Some(at) = &self.location {
            let (line, column) = (at.line.unwrap_or(0), at.column.unwrap_or(0));
            let location = lunarlight_doctor::Location::at_column(at.file.clone(), line, column);
            finding = finding.at(location);
        }
        for seen in &self.evidence {
            finding = finding.with(match &seen.value {
                Some(value) => lunarlight_doctor::Evidence::shown(seen.name.clone(), value.clone()),
                None => lunarlight_doctor::Evidence::withheld(seen.name.clone()),
            });
        }
        (self.id.clone(), self.title.clone(), finding)
    }
}
