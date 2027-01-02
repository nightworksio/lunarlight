//! `Lunarlight\Doctor\Report`, what a doctor found, rendered seven ways,
//! and `ExitCodes`, what its process exits with.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;

use super::{Check, Status, text};
use crate::failure;
use crate::number::count;

/// The codes a process exits with for a report, each from 0 to 255: of one
/// with a warning and no failure, and of one with a failure. A report that
/// holds, and one whose every check was skipped, is 0.
#[php_class]
#[php(name = "Lunarlight\\Doctor\\ExitCodes")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct ExitCodes {
    warn: u8,
    fail: u8,
}

#[php_impl]
impl ExitCodes {
    /// `warn` for a warning and `fail` for a failure.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a code no process exits with.
    pub fn __construct(warn: i64, fail: i64) -> Result<Self, PhpException> {
        Ok(Self {
            warn: code(warn)?,
            fail: code(fail)?,
        })
    }

    /// 1 on a failure and 0 otherwise: a warning is read, and does not stop
    /// a pipeline.
    pub fn failures() -> Self {
        Self { warn: 0, fail: 1 }
    }

    /// 1 on a warning and 2 on a failure: a pipeline tells the two apart,
    /// and stops on either.
    pub fn graded() -> Self {
        Self { warn: 1, fail: 2 }
    }

    /// The code of a report with a warning and no failure.
    #[php(getter)]
    pub fn get_warn(&self) -> i64 {
        i64::from(self.warn)
    }

    /// The code of a report with a failure.
    #[php(getter)]
    pub fn get_fail(&self) -> i64 {
        i64::from(self.fail)
    }
}

/// `given` as the code a process exits with.
///
/// # Errors
///
/// A `ValueError` where it is not from 0 to 255.
fn code(given: i64) -> Result<u8, PhpException> {
    u8::try_from(given)
        .map_err(|_| failure::value_error(format!("a process exits with 0 to 255, not {given}")))
}

/// What a doctor found: its checks in the order they ran, made once and
/// rendered as often as it is asked. Nothing here prints: where a rendering
/// goes is the application's choice. A dump shows its status alone.
#[php_class]
#[php(name = "Lunarlight\\Doctor\\Report")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Report(lunarlight_doctor::Report);

#[php_impl]
impl Report {
    /// The most bytes a step's summary takes, which `markdown()` is held to
    /// unless it is asked for less: 1 MiB, as a runner takes one.
    const STEP_SUMMARY: i64 = 1 << 20;

    /// What the doctor `name` found: `checks`, a list of `Check`. The JSON
    /// text of the application's own object, `extension`, is kept beside
    /// them: the JSON writes it as `extension` and the SARIF as its run's
    /// `properties.extension`, with the space between its tokens taken out.
    ///
    /// Nothing in `extension` is redacted, so an application writes no
    /// credential into it.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a check is no `Check`, and a `ValueError` where
    /// what a check is said by is no message for a sentence it has, or
    /// `extension` is not one JSON object with each key once, which quotes
    /// nothing of either.
    #[php(sensitive(extension))]
    pub fn __construct(
        name: BinarySlice<u8>,
        checks: &ZendHashTable,
        extension: Option<&str>,
    ) -> Result<Self, PhpException> {
        let mut report = lunarlight_doctor::Report::new(text(name));
        for check in checks.values() {
            let check = check.extract::<ClassRef<Check>>();
            let check = check.ok_or_else(|| failure::type_error("a Check was expected"))?;
            let (id, title, finding) = check.finding();
            match check.get_said() {
                Some(said) => report
                    .push_said(id, title, finding, &said)
                    .map_err(|refused| {
                        failure::value_error(format!(
                            "what a check is said by is not its messages: {refused}"
                        ))
                    })?,
                None => report.push(id, title, finding),
            }
        }
        if let Some(object) = extension {
            report.set_extension(object).map_err(|refused| {
                failure::value_error(format!("the extension is not one JSON object: {refused}"))
            })?;
        }
        Ok(Self(report))
    }

    /// The worst of its checks', or `Status::Skip` where it has no check or
    /// every one was skipped.
    #[php(getter)]
    pub fn get_status(&self) -> Status {
        match self.0.status() {
            lunarlight_doctor::Status::Fail => Status::Fail,
            lunarlight_doctor::Status::Warn => Status::Warn,
            lunarlight_doctor::Status::Ok => Status::Ok,
            lunarlight_doctor::Status::Skip => Status::Skip,
        }
    }

    /// The code a process exits with for it, by `codes`, those of
    /// `ExitCodes::failures()` where they are left out: 0 where it holds or
    /// was skipped.
    pub fn exit_code(&self, codes: Option<&ExitCodes>) -> i64 {
        let shipped = ExitCodes::failures();
        let codes = codes.unwrap_or(&shipped);
        let codes = lunarlight_doctor::ExitCodes {
            warn: codes.warn,
            fail: codes.fail,
        };
        i64::from(self.0.exit_code(codes))
    }

    /// Its lines for a person to read.
    pub fn text(&self) -> String {
        self.0.text().to_string()
    }

    /// Its JSON, in the format `schemas/doctor-report.schema.json`
    /// describes.
    pub fn json(&self) -> String {
        self.0.json().to_string()
    }

    /// Its annotations on a GitHub Actions run, one for each check that did
    /// not simply hold.
    pub fn github(&self) -> String {
        self.0.github().to_string()
    }

    /// The Markdown of a step's summary, within `within` bytes.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `within` is below 0.
    #[php(defaults(within = 1 << 20))]
    pub fn markdown(&self, within: i64) -> Result<String, PhpException> {
        let within = count(within, "the bytes of a summary")?;
        Ok(self.0.markdown().within(within).to_string())
    }

    /// Its SARIF 2.1.0 log, with a finding that points at no file put at the
    /// file `unplaced`, and every file written from the directory `root`,
    /// where each is given.
    pub fn sarif(&self, unplaced: Option<&str>, root: Option<&str>) -> String {
        self.0.sarif().located(unplaced, root).to_string()
    }

    /// GitLab's Code Quality report of it, with a finding that points at no
    /// file put at the file `unplaced`, where it is given.
    pub fn code_quality(&self, unplaced: Option<&str>) -> String {
        self.0.code_quality().located(unplaced).to_string()
    }

    /// The annotations of a check run, as JSON for a program that sends
    /// them to a forge: `placed`, each check that is one, and `unplaced`,
    /// the id of each that points at no file, which is put at the file
    /// `unplaced` where it is given.
    pub fn annotations(&self, unplaced: Option<&str>) -> String {
        self.0.annotated().located(unplaced).to_string()
    }
}
