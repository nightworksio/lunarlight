//! The bridge's `doctor` module, through the C ABI.

use std::ptr;

use lunarlight_c::doctor::{
    LunarlightReport, lunarlight_report_annotations, lunarlight_report_code_quality,
    lunarlight_report_exit_code, lunarlight_report_free, lunarlight_report_github,
    lunarlight_report_json, lunarlight_report_markdown, lunarlight_report_new,
    lunarlight_report_sarif, lunarlight_report_status, lunarlight_report_text,
};

use super::secret::{Secret, handles};
use super::{Failure, Owned, called, kept, text};

/// What a doctor found, made once and rendered as often as it is asked.
pub struct Report(pub Owned<LunarlightReport>);

/// The pointer and the length of `text`, or a null pointer where there is
/// none.
fn nullable(text: Option<&str>) -> (*const u8, usize) {
    text.map_or((ptr::null(), 0), |text| (text.as_ptr(), text.len()))
}

impl Report {
    pub fn new(report: &str, secrets: &[&Secret]) -> Result<Self, Failure> {
        let handles = handles(secrets);
        called(|out, failure| {
            // SAFETY: the report and the handles are lent for the call.
            unsafe {
                lunarlight_report_new(
                    report.as_ptr(),
                    report.len(),
                    handles.as_ptr(),
                    handles.len(),
                    out,
                    failure,
                )
            }
        })
        .map(|made| Self(Owned::new(made, lunarlight_report_free)))
    }

    pub fn status(&self) -> &'static str {
        kept(called(|out, failure| lunarlight_report_status(self.0.lent(), out, failure)).unwrap())
    }

    pub fn exit_code(&self, warn: u8, fail: u8) -> u8 {
        called(|out, failure| lunarlight_report_exit_code(self.0.lent(), warn, fail, out, failure))
            .unwrap()
    }

    pub fn text(&self) -> String {
        text(called(|out, failure| lunarlight_report_text(self.0.lent(), out, failure)).unwrap())
    }

    pub fn json(&self) -> String {
        text(called(|out, failure| lunarlight_report_json(self.0.lent(), out, failure)).unwrap())
    }

    pub fn github(&self) -> String {
        text(called(|out, failure| lunarlight_report_github(self.0.lent(), out, failure)).unwrap())
    }

    pub fn markdown(&self, within: usize) -> String {
        let written =
            called(|out, failure| lunarlight_report_markdown(self.0.lent(), within, out, failure));
        text(written.unwrap())
    }

    pub fn sarif(&self, unplaced: Option<&str>, root: Option<&str>) -> String {
        let ((unplaced, unplaced_len), (root, root_len)) = (nullable(unplaced), nullable(root));
        let written = called(|out, failure| {
            // SAFETY: the file and the directory are lent for the call, or
            // none.
            unsafe {
                lunarlight_report_sarif(
                    self.0.lent(),
                    unplaced,
                    unplaced_len,
                    root,
                    root_len,
                    out,
                    failure,
                )
            }
        });
        text(written.unwrap())
    }

    pub fn code_quality(&self, unplaced: Option<&str>) -> String {
        let (unplaced, unplaced_len) = nullable(unplaced);
        let written = called(|out, failure| {
            // SAFETY: the file is lent for the call, or none.
            unsafe {
                lunarlight_report_code_quality(self.0.lent(), unplaced, unplaced_len, out, failure)
            }
        });
        text(written.unwrap())
    }

    pub fn annotations(&self, unplaced: Option<&str>) -> String {
        let (unplaced, unplaced_len) = nullable(unplaced);
        let written = called(|out, failure| {
            // SAFETY: the file is lent for the call, or none.
            unsafe {
                lunarlight_report_annotations(self.0.lent(), unplaced, unplaced_len, out, failure)
            }
        });
        text(written.unwrap())
    }
}
