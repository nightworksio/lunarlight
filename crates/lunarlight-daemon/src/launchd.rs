//! launchd: a property list written, and what `launchctl print` says read.

use crate::daemon::{Daemon, Name, Restart, Scope, account, rooted, text};
use crate::error::Error;
use crate::ours;
use crate::state::State;

/// The property list that has launchd keep `daemon` running, marked as
/// `owner`'s: the text of `<name>.plist`, an agent for [`Scope::User`] and a
/// daemon for [`Scope::Machine`].
///
/// Each value is the text of an element, so XML's own characters are escaped
/// and nothing else is read in it: launchd hands each argument over as it
/// is.
///
/// # Errors
///
/// [`Error::Relative`] for a path that is not absolute,
/// [`Error::Unwritable`] for a value that holds a character XML does not
/// take, and [`Error::Unsaid`] for an account in an agent.
pub fn property_list(daemon: &Daemon, owner: &Name, scope: Scope) -> Result<String, Error> {
    daemon.hold_variables()?;
    daemon.hold_account(scope)?;
    let mut list = List(vec![
        "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">"
            .to_owned(),
        "<plist version=\"1.0\">".to_owned(),
        "<dict>".to_owned(),
    ]);
    list.string("Label", daemon.name.as_str());
    list.key("ProgramArguments");
    list.line(1, "<array>");
    let program = text("program", rooted("program", &daemon.program)?)?;
    list.line(2, &format!("<string>{program}</string>"));
    for argument in &daemon.arguments {
        let argument = text("argument", argument)?;
        list.line(2, &format!("<string>{argument}</string>"));
    }
    list.line(1, "</array>");
    if let Some(directory) = &daemon.directory {
        let directory = text("directory", rooted("directory", directory)?)?;
        list.string("WorkingDirectory", &directory);
    }
    if !daemon.variables.is_empty() {
        list.key("EnvironmentVariables");
        list.line(1, "<dict>");
        for (name, value) in &daemon.variables {
            list.line(2, &format!("<key>{name}</key>"));
            let value = text("variable", value)?;
            list.line(2, &format!("<string>{value}</string>"));
        }
        list.line(1, "</dict>");
    }
    if let Some(name) = &daemon.account {
        list.string("UserName", account(name)?);
    }
    if let Some(output) = &daemon.output {
        let output = text("output", rooted("output", output)?)?;
        list.string("StandardOutPath", &output);
        list.string("StandardErrorPath", &output);
    }
    list.key("RunAtLoad");
    list.line(1, "<true/>");
    match daemon.restart {
        Restart::Always => {
            list.key("KeepAlive");
            list.line(1, "<true/>");
        }
        Restart::OnFailure => {
            list.key("KeepAlive");
            list.line(1, "<dict>");
            list.line(2, "<key>SuccessfulExit</key>");
            list.line(2, "<false/>");
            list.line(1, "</dict>");
        }
        Restart::Never => {}
    }
    list.line(0, "</dict>");
    list.line(0, "</plist>\n");
    // The mark is on the first line, which opens a comment that ends here.
    // A property list needs no declaration before it.
    Ok(ours::list(owner)?.mark(&format!("-->\n{}", list.0.join("\n"))))
}

/// The lines of a property list.
struct List(Vec<String>);

impl List {
    fn line(&mut self, depth: usize, line: &str) {
        self.0.push(format!("{}{line}", "\t".repeat(depth)));
    }

    fn key(&mut self, key: &str) {
        self.line(1, &format!("<key>{key}</key>"));
    }

    /// `key` with `value`, which is escaped.
    fn string(&mut self, key: &str, value: &str) {
        self.key(key);
        self.line(1, &format!("<string>{value}</string>"));
    }
}

/// What `launchctl print` says of a job, in lines of `name = value`. Only
/// those of the job itself are read, which are one tab deep: those of what
/// it talks to lie deeper.
///
/// Apple says of this text that no program should rely on it, and has no
/// other that says as much, so what is not found is not said.
#[must_use]
pub fn printed(text: &str) -> State {
    let value = |name: &str| {
        text.lines()
            .filter_map(|line| line.strip_prefix('\t'))
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(" = "))
    };
    State {
        running: value("state").map(|state| state == "running"),
        // A job that is loaded is started as its list says.
        starts: Some(true),
        // A status that has a name is followed by it: `78: EX_CONFIG`.
        last_exit: value("last exit code")
            .and_then(|code| code.split(':').next())
            .and_then(|code| code.parse().ok()),
        place: value("path").map(str::to_owned),
    }
}
