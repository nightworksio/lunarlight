//! A doctor's report and its renderings, over the bridge's `doctor` module,
//! whose doc writes the report.
//!
//! A report is made once, `lunarlight_report_new`, from what its checks
//! found, each secret of its evidence a `LunarlightSecret` lent in a list
//! and named by its place in it, and rendered as often as it is asked. No
//! rendering shows a secret's value.

use std::mem::MaybeUninit;

use lunarlight_bridge::doctor::Report;

use crate::abi::{
    Broken, LunarlightBuffer, LunarlightFailure, LunarlightStatus, LunarlightStr, answered, called,
    handed, handle, held, place, secrets, text, text_or_none, told,
};
use crate::secret::LunarlightSecrets;

/// What a doctor found, made once and rendered as often as it is asked.
pub struct LunarlightReport(Report, Broken);

handle!(LunarlightReport(Report));

/// The report the JSON at `report` writes, each secret of its evidence the
/// one at its place among the handles of `secrets`, which are lent for the
/// call.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_report_new(
    report: *const u8,
    report_len: usize,
    secrets: LunarlightSecrets,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightReport>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `report_len` bytes at `report`.
        let report = unsafe { text(report, report_len) }?;
        // SAFETY: the caller lends the handles of `secrets`.
        let secrets = unsafe { self::secrets(secrets) }?;
        Ok(handed(
            out,
            LunarlightReport::of(Report::new(report, &secrets)?),
        ))
    })
}

/// The report's status, the worst of its checks': `ok`, `warn`, `fail`, or
/// `skip` where it has none or each was skipped. The library keeps it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_report_status(
    report: Option<&LunarlightReport>,
    out: Option<&mut MaybeUninit<LunarlightStr>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let status = held(report, "the report")?.0.status();
        Ok(told(out, LunarlightStr::of(status)))
    })
}

/// The exit code the report calls for, where a warning exits with `warn`
/// and a failure with `fail`: 0 where it holds or was skipped.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_report_exit_code(
    report: Option<&LunarlightReport>,
    warn: u8,
    fail: u8,
    out: Option<&mut MaybeUninit<u8>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(told(
            out,
            held(report, "the report")?.0.exit_code(warn, fail),
        ))
    })
}

/// The report as lines for a person to read.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_report_text(
    report: Option<&LunarlightReport>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    rendered(report, out, failure, Report::text)
}

/// The report as JSON, in the format `schemas/doctor-report.schema.json`
/// describes.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_report_json(
    report: Option<&LunarlightReport>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    rendered(report, out, failure, Report::json)
}

/// The report as annotations on a GitHub Actions run.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_report_github(
    report: Option<&LunarlightReport>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    rendered(report, out, failure, Report::github)
}

/// The report as the Markdown of a step's summary, within `within` bytes:
/// 1048576, a MiB, for a summary as a runner takes one.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_report_markdown(
    report: Option<&LunarlightReport>,
    within: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    rendered(report, out, failure, |report| report.markdown(within))
}

/// The report as a SARIF 2.1.0 log, with a finding that points at no file
/// put at the file the text at `unplaced` names, and every file written
/// from the directory the text at `root` names: neither where its pointer
/// is null.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_report_sarif(
    report: Option<&LunarlightReport>,
    unplaced: *const u8,
    unplaced_len: usize,
    root: *const u8,
    root_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let report = held(report, "the report")?;
        // SAFETY: the caller lends `unplaced_len` bytes at `unplaced`, or
        // none.
        let unplaced = unsafe { text_or_none(unplaced, unplaced_len) }?;
        // SAFETY: the caller lends `root_len` bytes at `root`, or none.
        let root = unsafe { text_or_none(root, root_len) }?;
        Ok(answered(out, report.0.sarif(unplaced, root)))
    })
}

/// The report as GitLab's Code Quality report, with a finding that points
/// at no file put at the file the text at `unplaced` names, or nowhere
/// where its pointer is null.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_report_code_quality(
    report: Option<&LunarlightReport>,
    unplaced: *const u8,
    unplaced_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let report = held(report, "the report")?;
        // SAFETY: the caller lends `unplaced_len` bytes at `unplaced`, or
        // none.
        let unplaced = unsafe { text_or_none(unplaced, unplaced_len) }?;
        Ok(answered(out, report.0.code_quality(unplaced)))
    })
}

/// The report as the annotations of a check run, JSON of each check that
/// is one and the id of each that is none, with a finding that points at
/// no file put at the file the text at `unplaced` names, or listed as
/// unplaced where its pointer is null.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_report_annotations(
    report: Option<&LunarlightReport>,
    unplaced: *const u8,
    unplaced_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let report = held(report, "the report")?;
        // SAFETY: the caller lends `unplaced_len` bytes at `unplaced`, or
        // none.
        let unplaced = unsafe { text_or_none(unplaced, unplaced_len) }?;
        Ok(answered(out, report.0.annotations(unplaced)))
    })
}

/// Hands over what `render` makes of `report`.
fn rendered(
    report: Option<&LunarlightReport>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
    render: impl FnOnce(&Report) -> String,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, render(&held(report, "the report")?.0)))
    })
}

/// Frees `report`. A null `report` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_report_free(report: Option<Box<LunarlightReport>>) {
    drop(report);
}
