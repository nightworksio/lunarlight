//! `install`: the tools a tier runs, installed from the manifest of pins,
//! as the kit's jobs install them.

use std::ffi::OsStr;

use lunarlight_doctor::{Finding, Report};

use crate::Tools;
use crate::checks::{failed, missing};
use crate::kit::Kit;

/// The tools `install` installs, each by its name in the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    /// The tools, at least one.
    pub tools: Vec<String>,
}

/// Each of `install`'s tools installed by the kit's `install-tool.sh`,
/// which the command carries, from the manifest the run holds its tools
/// to: the release asset the pin names, downloaded and held to its SHA-256
/// before it is unpacked into `~/.cargo/bin`, with `home` as the home
/// directory where the job names one. Each tool is a check of its own,
/// whatever the one before it found. It asks the network.
#[must_use]
pub fn install(tools: &Tools, kit: &Kit, home: Option<&str>, install: &Install) -> Report {
    let mut report = Report::new("lunarlight-check install");
    let script = kit.script("install-tool.sh");
    let mut with = vec![("RUNNER_TEMP", kit.directory().as_os_str())];
    if let Some(home) = home {
        with.push(("HOME", OsStr::new(home)));
    }
    for tool in &install.tools {
        let arguments = [script.as_os_str(), OsStr::new(tool)];
        let finding = match tools.run_with("bash", &arguments, &with) {
            None => missing("bash", "Installing"),
            Some(ran) if ran.passed() => Finding::ok(format!("{tool} is installed at its pin")),
            Some(ran) => failed(
                Finding::fail(
                    format!("{tool} cannot be installed at its pin"),
                    "jq, curl or tar is not on the PATH, the manifest names no such tool, \
                     the download failed, or what was downloaded is not what the pin's \
                     SHA-256 says",
                    "put on the PATH what the output names, name a tool the manifest pins, \
                     or pin the release asset it names",
                ),
                &ran,
            ),
        };
        report.push("install", tool.as_str(), finding);
    }
    report
}
