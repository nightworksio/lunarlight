//! A doctor's report, and its renderings.

use lunarlight_bridge::doctor;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::doctor::{
    Failure, Findings, Guest, GuestReport, Refusal, Report, Status,
};
use crate::crossing::{Request, length};

refused!(Failure, Refusal);

/// What a doctor found.
pub struct Made(doctor::Report);

impl GuestReport for Made {
    fn new(findings: Findings<'_>) -> Result<Report, Failure> {
        let request = Request::of(&findings)?;
        let report = doctor::Report::new(&request.text(), &request.secrets())?;
        Ok(Report::new(Self(report)))
    }

    fn status(&self) -> Status {
        match self.0.status() {
            "ok" => Status::Ok,
            "warn" => Status::Warn,
            "skip" => Status::Skip,
            _ => Status::Fail,
        }
    }

    fn exit_code(&self, warn: u8, fail: u8) -> u8 {
        self.0.exit_code(warn, fail)
    }

    fn text(&self) -> String {
        self.0.text()
    }

    fn json(&self) -> String {
        self.0.json()
    }

    fn github(&self) -> String {
        self.0.github()
    }

    fn markdown(&self, within: u32) -> String {
        self.0.markdown(length(within))
    }

    fn sarif(&self, unplaced: Option<String>, root: Option<String>) -> String {
        self.0.sarif(unplaced.as_deref(), root.as_deref())
    }

    fn code_quality(&self, unplaced: Option<String>) -> String {
        self.0.code_quality(unplaced.as_deref())
    }

    fn annotations(&self, unplaced: Option<String>) -> String {
        self.0.annotations(unplaced.as_deref())
    }
}

impl Guest for Component {
    type Report = Made;
}
