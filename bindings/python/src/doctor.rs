//! `doctor`: the bridge's report, a class holding it, made from what the
//! checks found as JSON, each secret of its evidence handed beside it, and
//! rendered as often as it is asked.

use lunarlight_bridge::doctor as bridge;
use pyo3::prelude::*;
use pyo3::types::PyList;

use crate::failure::{answered, guarded_over};
use crate::secrets::{Lent, lent, named};

/// Adds the class and the constant of `doctor` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Report>()?;
    module.add("DOCTOR_STEP_SUMMARY", bridge::STEP_SUMMARY)?;
    Ok(())
}

/// What a doctor found.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Report(bridge::Report);

#[pymethods]
impl Report {
    /// The report the JSON `report` writes, each secret of its evidence the
    /// one at its place in `values`, named by the name at the same place in
    /// `names`, where it is given one.
    #[new]
    #[pyo3(signature = (report, values = Vec::new(), names = None))]
    fn new(report: &str, values: Vec<Lent>, names: Option<&Bound<'_, PyList>>) -> PyResult<Self> {
        let secrets = named(values, names)?;
        guarded_over(report.len(), || {
            bridge::Report::new(report, &lent(&secrets)).map(Self)
        })
    }

    /// Its status, the worst of its checks'.
    fn status(&self) -> PyResult<&'static str> {
        answered(|| self.0.status())
    }

    /// The exit code it calls for, where a warning exits with `warn` and a
    /// failure with `fail`.
    fn exit_code(&self, warn: u8, fail: u8) -> PyResult<u8> {
        answered(|| self.0.exit_code(warn, fail))
    }

    /// Its lines for a person to read.
    fn text(&self) -> PyResult<String> {
        answered(|| self.0.text())
    }

    /// Its JSON.
    fn json(&self) -> PyResult<String> {
        answered(|| self.0.json())
    }

    /// Its annotations on a GitHub Actions run.
    fn github(&self) -> PyResult<String> {
        answered(|| self.0.github())
    }

    /// The Markdown of a step's summary, within `within` bytes.
    fn markdown(&self, within: usize) -> PyResult<String> {
        answered(|| self.0.markdown(within))
    }

    /// Its SARIF, a finding that points at no file put at `unplaced`, and
    /// every file written from the directory `root`, where each is given.
    fn sarif(&self, unplaced: Option<&str>, root: Option<&str>) -> PyResult<String> {
        answered(|| self.0.sarif(unplaced, root))
    }

    /// GitLab's Code Quality of it, a finding that points at no file put at
    /// `unplaced`, where it is given.
    fn code_quality(&self, unplaced: Option<&str>) -> PyResult<String> {
        answered(|| self.0.code_quality(unplaced))
    }

    /// The annotations of a check run, as JSON, a finding that points at no
    /// file put at `unplaced`, where it is given.
    fn annotations(&self, unplaced: Option<&str>) -> PyResult<String> {
        answered(|| self.0.annotations(unplaced))
    }
}
