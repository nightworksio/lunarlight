//! `Lunarlight\Ci\Log`, `LogLine` and `Annotation`: what a job writes to
//! its log, its step's outputs and its summary without a runner reading a
//! command in it that the job did not mean, and the commands it does mean.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_json::Options;

use crate::entries::invalid_argument_exception;
use crate::failure;
use crate::http::refusal::{Refusal as _, kinds, refusal};
use crate::json::Limits;
use crate::number::count;
#[cfg(feature = "problem")]
use crate::problem::{Explain, PhpInterfaceExplain};
use crate::secret::Secret;
use crate::thrown::{made_by_factories, thrown_by_factories};

kinds!(
    /// How loud an annotation is.
    Level = "Lunarlight\\Ci\\Level", default Notice, into lunarlight_ci::Level, [
        /// Worth knowing, and no fault.
        Notice = "Notice": "notice",
        /// A warning.
        Warning = "Warning": "warning",
        /// An error.
        Error = "Error": "error",
    ]
);

kinds!(
    /// Why a step's output cannot be written.
    OutputFault = "Lunarlight\\Ci\\OutputFault", default Name, [
        /// The name is empty, or holds a line break, `=` or `<`, each of
        /// which the runner reads as the end of a name.
        Name = "Name": "name",
        /// The delimiter is empty, holds a line break, or is in the name.
        Delimiter = "Delimiter": "delimiter",
        /// The delimiter is in the value, which would end it there.
        DelimiterInValue = "DelimiterInValue": "delimiter_in_value",
    ]
);

refusal!(
    /// A step's output that cannot be written: why, in the words every
    /// language gives it, and nothing of its value.
    OutputError = "Lunarlight\\Ci\\OutputError" extends invalid_argument_exception "\\InvalidArgumentException",
    told lunarlight_ci::OutputError, reason OutputFault
);

/// What a job writes to its log without a runner reading a command in it,
/// and the commands it means. Of static methods alone.
#[php_class]
#[php(name = "Lunarlight\\Ci\\Log")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Log;

#[php_impl]
impl Log {
    /// The JSON `text` on one line of a log, in which no runner reads a
    /// command and whatever reads it as JSON reads what the text said, or
    /// nothing where it is no JSON within `limits`, `Lunarlight\Json\Limits`'
    /// own where they are left out.
    #[php(sensitive(text))]
    pub fn inert_json(text: &str, limits: Option<&Limits>) -> Option<String> {
        let options = Options::new().limits(Limits::or_own(limits));
        lunarlight_ci::inert_json_within(text, &options)
    }

    /// The commands that mask `secret` in the log, each a `Secret`: the
    /// whole of it, and each of its lines that holds more than white space,
    /// as a runner masks line by line.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `secret` is no UTF-8, which no runner masks.
    pub fn masks(secret: &Secret) -> Result<Vec<Secret>, PhpException> {
        let value = std::str::from_utf8(secret.0.expose())
            .ok()
            .ok_or("a secret a log masks is UTF-8")
            .map_err(failure::value_error)?;
        let value = lunarlight_secret::Secret::new(value.to_owned());
        let masks = lunarlight_ci::masks(&value);
        Ok(masks.iter().map(Secret::of_text).collect())
    }

    /// What a step appends to its output file to set `name` to `value`,
    /// with `delimiter` around a value of several lines.
    ///
    /// # Errors
    ///
    /// An `OutputError` where the name or the delimiter cannot be written,
    /// or the delimiter is in the value.
    #[php(sensitive(value))]
    pub fn output(name: &str, value: &str, delimiter: &str) -> Result<String, PhpException> {
        lunarlight_ci::output(name, value, delimiter).map_err(OutputError::thrown)
    }

    /// A step's summary: `head`, then as many of `sections` as fit within
    /// `within` bytes, a step's own limit where it is left out, in their
    /// order, and `leftOut` where any is left out, in which `{limit}`,
    /// `{left}` and `{total}` stand for the most bytes, the sections left
    /// out and the sections handed.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `within` is below 0.
    pub fn summary(
        head: &str,
        sections: Vec<String>,
        leftOut: &str,
        within: Option<i64>,
    ) -> Result<String, PhpException> {
        let within = within.map(|within| count::<usize>(within, "a number of bytes"));
        let within = within
            .transpose()?
            .unwrap_or(lunarlight_ci::MOST_STEP_SUMMARY_BYTES);
        let summary = lunarlight_ci::Summary::new(head, &sections).within(within);
        Ok(summary.written(|cut| {
            leftOut
                .replace("{limit}", &cut.limit.to_string())
                .replace("{left}", &cut.left.to_string())
                .replace("{total}", &cut.total.to_string())
        }))
    }
}

/// One line of a log written to in pieces: each piece as a runner reads no
/// command in it that the line did not start, the line it leaves open
/// remembered.
#[php_class]
#[php(name = "Lunarlight\\Ci\\LogLine")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct LogLine(lunarlight_ci::LogLine);

#[php_impl]
impl LogLine {
    /// A line with nothing written to it.
    pub fn __construct() -> Self {
        Self::default()
    }

    /// `text` as it is written to the line, where `ended` says that a line
    /// break is written after it, which the caller writes.
    #[php(sensitive(text))]
    pub fn written(&mut self, text: &str, ended: bool) -> String {
        self.0.written(text, ended)
    }

    /// What a dump shows: nothing of what the line holds.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        Ok(ZendHashTable::new())
    }
}

/// The command that annotates a step with a message at a level, with the
/// title and the place in a file it is given. Each setting answers a new
/// annotation.
#[php_class]
#[php(name = "Lunarlight\\Ci\\Annotation")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default, Clone)]
pub struct Annotation {
    level: Level,
    message: String,
    title: Option<String>,
    file: Option<String>,
    line: Option<u64>,
    end_line: Option<u64>,
    column: Option<u64>,
    end_column: Option<u64>,
}

#[php_impl]
impl Annotation {
    /// `message` at `level`, with no title and in no file.
    pub fn __construct(level: Level, message: String) -> Self {
        Self {
            level,
            message,
            ..Self::default()
        }
    }

    /// This annotation, under `title`.
    pub fn title(&self, title: String) -> Self {
        Self {
            title: Some(title),
            ..self.clone()
        }
    }

    /// This annotation, of the file at `path`.
    pub fn file(&self, path: String) -> Self {
        Self {
            file: Some(path),
            ..self.clone()
        }
    }

    /// This annotation, from line `line`, the first being 1.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn line(&self, line: i64) -> Result<Self, PhpException> {
        Ok(Self {
            line: Some(count(line, "a line")?),
            ..self.clone()
        })
    }

    /// This annotation, to line `line`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn end_line(&self, line: i64) -> Result<Self, PhpException> {
        Ok(Self {
            end_line: Some(count(line, "a line")?),
            ..self.clone()
        })
    }

    /// This annotation, from column `column`, the first being 1.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn column(&self, column: i64) -> Result<Self, PhpException> {
        Ok(Self {
            column: Some(count(column, "a column")?),
            ..self.clone()
        })
    }

    /// This annotation, to column `column`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn end_column(&self, column: i64) -> Result<Self, PhpException> {
        Ok(Self {
            end_column: Some(count(column, "a column")?),
            ..self.clone()
        })
    }

    /// The command, one line without its end. Every text is escaped, so
    /// nothing in it ends the command or starts another.
    pub fn __to_string(&self) -> String {
        let mut annotation = lunarlight_ci::Annotation::new(self.level.read(), &self.message);
        if let Some(title) = &self.title {
            annotation = annotation.title(title);
        }
        if let Some(file) = &self.file {
            annotation = annotation.file(file);
        }
        if let Some(line) = self.line {
            annotation = annotation.line(line);
        }
        if let Some(line) = self.end_line {
            annotation = annotation.end_line(line);
        }
        if let Some(column) = self.column {
            annotation = annotation.column(column);
        }
        if let Some(column) = self.end_column {
            annotation = annotation.end_column(column);
        }
        annotation.to_string()
    }
}
