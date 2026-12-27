//! `doctor`, over the component.

use super::secret::Secret;
use super::{Failure, typed};
use crate::caller::nightworksio::lunarlight::doctor as wit;

refused!(wit::Failure);

pub struct Report(wit::Report);

impl Report {
    pub fn new(report: &str, secrets: &[&Secret]) -> Result<Self, Failure> {
        let findings: wit::Findings<'_> = typed(report, secrets).unwrap();
        Ok(Self(wit::Report::new(&findings)?))
    }

    pub fn status(&self) -> &'static str {
        match self.0.status() {
            wit::Status::Ok => "ok",
            wit::Status::Warn => "warn",
            wit::Status::Fail => "fail",
            wit::Status::Skip => "skip",
        }
    }

    pub fn exit_code(&self, warn: u8, fail: u8) -> u8 {
        self.0.exit_code(warn, fail)
    }

    pub fn text(&self) -> String {
        self.0.text()
    }

    pub fn json(&self) -> String {
        self.0.json()
    }

    pub fn github(&self) -> String {
        self.0.github()
    }

    pub fn markdown(&self, within: usize) -> String {
        self.0.markdown(u32::try_from(within).unwrap())
    }

    pub fn sarif(&self, unplaced: Option<&str>, root: Option<&str>) -> String {
        self.0.sarif(unplaced, root)
    }

    pub fn code_quality(&self, unplaced: Option<&str>) -> String {
        self.0.code_quality(unplaced)
    }

    pub fn annotations(&self, unplaced: Option<&str>) -> String {
        self.0.annotations(unplaced)
    }
}
