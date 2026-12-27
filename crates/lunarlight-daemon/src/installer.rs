//! What installs a program, asks after it and takes it away.

use std::fmt;
use std::time::Duration;

use lunarlight_clock::Timer;
use lunarlight_config::{Marker, Standing};
use lunarlight_files::{Below, Files, FilesErrorKind, Kept};
use lunarlight_secret::withheld::Quoted;

use crate::commands::{Commands, Program, Ran};
use crate::daemon::{Daemon, Name, Scope};
use crate::error::{DaemonError, Error};
use crate::manager::Manager;
use crate::state::State;
use crate::{launchd, ours, systemd, task};

/// The most bytes a definition holds. A longer one is neither written nor
/// read: it is somebody else's.
pub const MOST_DEFINITION_BYTES: usize = 65_536;

/// [`MOST_DEFINITION_BYTES`], as the files port counts them.
const MOST: u64 = MOST_DEFINITION_BYTES as u64;

/// The most characters of what a manager said that an error keeps.
const MOST_SAID: usize = 400;

/// How long is waited between two looks at a program that was told to stop.
const PAUSE: Duration = Duration::from_millis(500);

/// How often it is looked at. A manager kills a program that does not stop:
/// launchd after 20 seconds.
const LOOKS: u32 = 60;

/// What `launchctl` ends with where it knows no such job, and no such person
/// that is signed in.
const NO_JOB: [i32; 2] = [113, 112];

/// What `launchctl bootout` ends with where the job is gone already, and
/// where it is still stopping.
const LEAVING: [i32; 2] = [3, 36];

/// What `launchctl kickstart` ends with where the job runs already.
const BEGUN: i32 = 37;

/// What `schtasks` ends with, asked for an `HRESULT`, where there is no such
/// task.
const NO_TASK: i32 = 0x8007_0002_u32.cast_signed();

/// And where the task it is to end does not run.
const NOT_RUNNING: i32 = 0x8004_130B_u32.cast_signed();

/// Whose the definition under a name is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Whose {
    /// There is none.
    Nobody,
    /// The caller's, as it was written.
    Ours,
    /// The caller's, and somebody changed it since. Task Scheduler does not
    /// tell.
    Changed,
    /// Somebody else's.
    Foreign,
}

/// What is known of a program under a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    /// Whose its definition is.
    pub whose: Whose,
    /// What its manager says of it.
    pub state: State,
}

/// What installing a program came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Installed {
    /// There was none, and it runs.
    New,
    /// It was the caller's and differed, and runs as it is said.
    Replaced,
    /// It was there as it is said, and runs.
    Same,
}

/// What installs programs with one manager, asks after them and takes them
/// away, for one owner.
///
/// A definition carries the owner's name and a digest. Under a name that has
/// a definition without them, or one somebody changed since, nothing is
/// written, stopped or removed.
///
/// Each step may be done again: installing or removing a program after a
/// failure half way goes on from what it finds.
pub struct Installer<F, C, T> {
    manager: Manager,
    owner: Name,
    files: F,
    directory: String,
    commands: C,
    timer: T,
    over_changes: bool,
}

/// Its ports are not shown.
impl<F, C, T> fmt::Debug for Installer<F, C, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Installer")
            .field("manager", &self.manager)
            .field("owner", &self.owner.as_str())
            .field("directory", &self.directory)
            .finish_non_exhaustive()
    }
}

impl<F: Files, C: Commands, T: Timer> Installer<F, C, T> {
    /// What installs programs for `owner` with `manager`, whose definitions
    /// are in `files`, rooted at the absolute path `directory`.
    ///
    /// That directory is the one the manager reads. Task Scheduler keeps its
    /// tasks itself and is handed each in no file, so on Windows nothing is
    /// read or written there.
    #[must_use]
    pub fn new(
        manager: Manager,
        owner: Name,
        files: F,
        directory: impl Into<String>,
        commands: C,
        timer: T,
    ) -> Self {
        Self {
            manager,
            owner,
            files,
            directory: directory.into(),
            commands,
            timer,
            over_changes: false,
        }
    }

    /// The same, writing over and removing a definition of the owner's that
    /// somebody changed, where `over` says so.
    #[must_use]
    pub fn replacing_changes(self, over: bool) -> Self {
        Self {
            over_changes: over,
            ..self
        }
    }

    /// Writes the definition of `daemon`, has the manager read it, and
    /// starts the program. One that is there as it is said is left running,
    /// and started where it does not run.
    ///
    /// The program of a definition that differs is stopped before the new
    /// one is written. So a call that fails half way leaves none that runs
    /// by the old definition beside a file that says the new one, which the
    /// next call would take for done.
    ///
    /// # Errors
    ///
    /// Where the definition cannot be written, where something of somebody
    /// else's stands under the name, and where the files or the manager
    /// refuse. A definition that was written stays, and the next call goes
    /// on from it.
    pub async fn install(&self, daemon: &Daemon) -> Result<Installed, DaemonError> {
        let owner = &self.owner;
        let text = match &self.manager {
            Manager::Systemd(scope) => systemd::unit(daemon, owner, *scope)?,
            Manager::Agent { .. } => launchd::property_list(daemon, owner, Scope::User)?,
            Manager::Launchd => launchd::property_list(daemon, owner, Scope::Machine)?,
            Manager::PersonTask { person } => task::task(daemon, owner, task::For::Person(person))?,
            Manager::MachineTask => task::task(daemon, owner, task::For::Machine)?,
        };
        if text.len() > MOST_DEFINITION_BYTES {
            return Err(Error::Unwritable { what: "length" }.into());
        }
        let name = &daemon.name;
        match &self.manager {
            Manager::Systemd(scope) => self.install_unit(name, *scope, text).await,
            Manager::Agent { .. } | Manager::Launchd => self.install_job(name, text).await,
            Manager::PersonTask { .. } | Manager::MachineTask => {
                self.install_task(name, &text).await
            }
        }
    }

    /// Whose the definition under `name` is, and what the manager says of
    /// the program.
    ///
    /// # Errors
    ///
    /// Where the files or the manager refuse.
    pub async fn known(&self, name: &Name) -> Result<Known, DaemonError> {
        match &self.manager {
            Manager::Systemd(scope) => {
                let state = self.unit(name, *scope).await?;
                let whose = self.found(name).await?.0;
                // A unit of a package lies in a directory of the system's.
                let elsewhere = whose == Whose::Nobody && self.is_elsewhere(name, &state);
                let whose = if elsewhere { Whose::Foreign } else { whose };
                Ok(Known { whose, state })
            }
            Manager::Agent { .. } | Manager::Launchd => {
                let job = self.job(name).await?;
                let whose = self.found(name).await?.0;
                let foreign = job.as_ref().is_some_and(|job| self.is_elsewhere(name, job));
                Ok(Known {
                    whose: if foreign { Whose::Foreign } else { whose },
                    state: job.unwrap_or_default(),
                })
            }
            Manager::PersonTask { .. } | Manager::MachineTask => {
                let (whose, _) = self.registered(name).await?;
                let state = if whose == Whose::Nobody {
                    State::default()
                } else {
                    self.task(name).await?
                };
                Ok(Known { whose, state })
            }
        }
    }

    /// Stops the program under `name` and takes its definition away, and
    /// answers whether there was one.
    ///
    /// # Errors
    ///
    /// Where the definition is somebody else's, or was changed, and where
    /// the files or the manager refuse.
    pub async fn remove(&self, name: &Name) -> Result<bool, DaemonError> {
        match &self.manager {
            Manager::Systemd(scope) => {
                let unit = format!("{name}.service");
                if self.held(name).await?.is_none() {
                    return Ok(false);
                }
                self.systemctl(*scope, &["disable", "--now", &unit]).await?;
                self.files.remove(&self.path(name)?).await?;
                self.systemctl(*scope, &["daemon-reload"]).await?;
            }
            Manager::Agent { .. } | Manager::Launchd => {
                if self.held(name).await?.is_none() {
                    return Ok(false);
                }
                self.unload(name).await?;
                self.files.remove(&self.path(name)?).await?;
            }
            Manager::PersonTask { .. } | Manager::MachineTask => {
                match self.registered(name).await?.0 {
                    Whose::Nobody => return Ok(false),
                    Whose::Ours => {}
                    Whose::Changed | Whose::Foreign => return Err(self.foreign(name)),
                }
                self.stop(name).await?;
                let task = format!("\\{name}");
                self.schtasks(&["/Delete", "/TN", &task, "/F"]).await?;
            }
        }
        Ok(true)
    }

    async fn install_unit(
        &self,
        name: &Name,
        scope: Scope,
        text: String,
    ) -> Result<Installed, DaemonError> {
        let held = self.held(name).await?;
        let known = self.unit(name, scope).await?;
        if held.is_none() && self.is_elsewhere(name, &known) {
            // A package's unit of this name, which one here would hide.
            let place = known.place.unwrap_or_default();
            return Err(DaemonError::Foreign { place });
        }
        let unit = format!("{name}.service");
        if differs(held.as_ref(), &text) && known.running == Some(true) {
            self.systemctl(scope, &["stop", &unit]).await?;
        }
        let installed = self.place(name, held.as_ref(), text).await?;
        self.systemctl(scope, &["daemon-reload"]).await?;
        self.systemctl(scope, &["enable", &unit]).await?;
        let begin = match installed {
            Installed::Same => "start",
            Installed::New | Installed::Replaced => "restart",
        };
        self.systemctl(scope, &[begin, &unit]).await?;
        Ok(installed)
    }

    async fn install_job(&self, name: &Name, text: String) -> Result<Installed, DaemonError> {
        let held = self.held(name).await?;
        let job = self.job(name).await?;
        if let Some(job) = &job
            && (held.is_none() || self.is_elsewhere(name, job))
        {
            let place = job.place.clone().unwrap_or_else(|| name.to_string());
            return Err(DaemonError::Foreign { place });
        }
        if differs(held.as_ref(), &text) {
            self.unload(name).await?;
        }
        let installed = self.place(name, held.as_ref(), text).await?;
        let (domain, target) = (self.domain(), self.target(name));
        if installed == Installed::Same
            && let Some(job) = job
        {
            if job.running != Some(true) {
                self.begin(&target).await?;
            }
            return Ok(installed);
        }
        self.launchctl(&["enable", &target]).await?;
        self.launchctl(&["bootstrap", &domain, &self.absolute(name)])
            .await?;
        Ok(installed)
    }

    async fn install_task(&self, name: &Name, text: &str) -> Result<Installed, DaemonError> {
        let task = format!("\\{name}");
        let (whose, digest) = self.registered(name).await?;
        let installed = match whose {
            Whose::Nobody => Installed::New,
            Whose::Ours if digest == task::owned(text.as_bytes(), &self.owner) => Installed::Same,
            Whose::Ours => Installed::Replaced,
            Whose::Changed | Whose::Foreign => return Err(self.foreign(name)),
        };
        if installed == Installed::Same {
            if self.task(name).await?.running != Some(true) {
                self.schtasks(&["/Run", "/TN", &task]).await?;
            }
            return Ok(installed);
        }
        let replaces = installed == Installed::Replaced;
        if replaces {
            self.stop(name).await?;
        }
        let scope = match &self.manager {
            Manager::PersonTask { .. } => Scope::User,
            _ => Scope::Machine,
        };
        // Handed over in no file: whoever could change one before it is read
        // would have the machine run what they say.
        let arguments = task::registers(name, scope, replaces).to_vec();
        let input = task::ascii(text).into_bytes();
        let shell = Program::Powershell;
        let ran = self.commands.run(shell, arguments, input).await?;
        if ran.status != Some(0) {
            return Err(refused(shell, &ran));
        }
        self.schtasks(&["/Run", "/TN", &task]).await?;
        Ok(installed)
    }

    /// Writes `text` as the definition under `name`, in place of `held`.
    async fn place(
        &self,
        name: &Name,
        held: Option<&String>,
        text: String,
    ) -> Result<Installed, DaemonError> {
        let path = self.path(name)?;
        match held {
            Some(held) if *held == text => return Ok(Installed::Same),
            Some(_) => {
                let written = text.into_bytes();
                self.files.write(&path, written, Kept::SHARED).await?;
                return Ok(Installed::Replaced);
            }
            None => {}
        }
        if self
            .files
            .create(&path, text.into_bytes(), Kept::SHARED)
            .await?
        {
            return Ok(Installed::New);
        }
        // Somebody made one since it was looked for.
        Err(self.foreign(name))
    }

    /// The definition under `name` where it is the owner's to write over and
    /// remove; nothing where there is none.
    async fn held(&self, name: &Name) -> Result<Option<String>, DaemonError> {
        let place = || self.absolute(name);
        match self.found(name).await? {
            (Whose::Nobody, _) => Ok(None),
            (Whose::Ours, text) => Ok(text),
            (Whose::Changed, text) if self.over_changes => Ok(text),
            (Whose::Changed, _) => Err(DaemonError::Changed { place: place() }),
            (Whose::Foreign, _) => Err(DaemonError::Foreign { place: place() }),
        }
    }

    /// Whose the file of `name` is, with its text where it is the owner's.
    async fn found(&self, name: &Name) -> Result<(Whose, Option<String>), DaemonError> {
        let read = match self.files.read(&self.path(name)?, MOST).await {
            Ok(read) => read,
            // A link, as systemd masks a unit by, or a file no owner wrote.
            Err(error)
                if matches!(
                    error.reason(),
                    FilesErrorKind::Escaped | FilesErrorKind::TooLarge
                ) =>
            {
                return Ok((Whose::Foreign, None));
            }
            Err(error) => return Err(error.into()),
        };
        let Some(read) = read else {
            return Ok((Whose::Nobody, None));
        };
        let Ok(text) = String::from_utf8(read) else {
            return Ok((Whose::Foreign, None));
        };
        let whose = match self.marker()?.check(&text) {
            Standing::Ours(_) => Whose::Ours,
            Standing::Changed => Whose::Changed,
            Standing::Unmarked => return Ok((Whose::Foreign, None)),
        };
        Ok((whose, Some(text)))
    }

    fn marker(&self) -> Result<Marker, Error> {
        match &self.manager {
            Manager::Systemd(_) => ours::unit(&self.owner),
            _ => ours::list(&self.owner),
        }
    }

    /// What systemd says of the unit of `name`.
    async fn unit(&self, name: &Name, scope: Scope) -> Result<State, DaemonError> {
        let unit = format!("{name}.service");
        let ask = ["show", "--property", systemd::PROPERTIES, "--", &unit];
        let said = self.systemctl(scope, &ask).await?;
        Ok(systemd::shown(&String::from_utf8_lossy(&said.output)))
    }

    async fn systemctl(&self, scope: Scope, arguments: &[&str]) -> Result<Ran, DaemonError> {
        let asked: Vec<&str> = match scope {
            Scope::User => [&["--user"][..], arguments].concat(),
            Scope::Machine => arguments.to_vec(),
        };
        self.done(Program::Systemctl, &asked).await
    }

    /// What launchd says of the job of `name`; nothing where it knows none.
    async fn job(&self, name: &Name) -> Result<Option<State>, DaemonError> {
        let target = self.target(name);
        let ran = self.run(Program::Launchctl, &["print", &target]).await?;
        match ran.status {
            Some(0) => Ok(Some(launchd::printed(&String::from_utf8_lossy(
                &ran.output,
            )))),
            Some(status) if NO_JOB.contains(&status) => Ok(None),
            _ => Err(refused(Program::Launchctl, &ran)),
        }
    }

    /// Whether what `state` is of was read from another file than the one
    /// under `name`.
    fn is_elsewhere(&self, name: &Name, state: &State) -> bool {
        state
            .place
            .as_ref()
            .is_some_and(|place| *place != self.absolute(name))
    }

    /// Has launchd let the job of `name` go, and waits until it did: it
    /// takes no job of a name whose last one is still stopping.
    async fn unload(&self, name: &Name) -> Result<(), DaemonError> {
        if self.job(name).await?.is_none() {
            return Ok(());
        }
        let target = self.target(name);
        let ran = self.run(Program::Launchctl, &["bootout", &target]).await?;
        let left = |status: i32| status == 0 || LEAVING.contains(&status);
        if !ran.status.is_some_and(left) {
            return Err(refused(Program::Launchctl, &ran));
        }
        for _ in 0..LOOKS {
            if self.job(name).await?.is_none() {
                return Ok(());
            }
            self.timer.sleep(PAUSE).await;
        }
        Err(DaemonError::Running)
    }

    /// Has launchd start the job `target`, which it holds and does not run.
    async fn begin(&self, target: &str) -> Result<(), DaemonError> {
        let ran = self.run(Program::Launchctl, &["kickstart", target]).await?;
        if matches!(ran.status, Some(0 | BEGUN)) {
            Ok(())
        } else {
            Err(refused(Program::Launchctl, &ran))
        }
    }

    async fn launchctl(&self, arguments: &[&str]) -> Result<Ran, DaemonError> {
        self.done(Program::Launchctl, arguments).await
    }

    /// Where launchd keeps the job: with the person or with the machine.
    fn domain(&self) -> String {
        match &self.manager {
            Manager::Agent { user } => format!("gui/{user}"),
            _ => "system".to_owned(),
        }
    }

    fn target(&self, name: &Name) -> String {
        format!("{}/{name}", self.domain())
    }

    /// Whose the task `name` is, with the digest it carries where it is the
    /// owner's.
    async fn registered(&self, name: &Name) -> Result<(Whose, Option<String>), DaemonError> {
        let task = format!("\\{name}");
        let ask = ["/Query", "/TN", &task, "/XML", "/HRESULT"];
        let ran = self.run(Program::Schtasks, &ask).await?;
        match ran.status {
            Some(0) => {
                let digest = task::owned(&ran.output, &self.owner);
                let ours = digest.is_some();
                let whose = if ours { Whose::Ours } else { Whose::Foreign };
                Ok((whose, digest))
            }
            Some(NO_TASK) => Ok((Whose::Nobody, None)),
            _ => Err(refused(Program::Schtasks, &ran)),
        }
    }

    /// What Task Scheduler says of the task `name`, which is there.
    async fn task(&self, name: &Name) -> Result<State, DaemonError> {
        let task = format!("\\{name}");
        let ask = [
            "/Query", "/TN", &task, "/FO", "CSV", "/V", "/NH", "/HRESULT",
        ];
        let ran = self.done(Program::Schtasks, &ask).await?;
        Ok(task::queried(&ran.output))
    }

    /// Ends the task `name` where it runs, and waits until it did.
    async fn stop(&self, name: &Name) -> Result<(), DaemonError> {
        let task = format!("\\{name}");
        let ask = ["/End", "/TN", &task, "/HRESULT"];
        let ran = self.run(Program::Schtasks, &ask).await?;
        if !matches!(ran.status, Some(0 | NOT_RUNNING)) {
            return Err(refused(Program::Schtasks, &ran));
        }
        for _ in 0..LOOKS {
            if self.task(name).await?.running != Some(true) {
                return Ok(());
            }
            self.timer.sleep(PAUSE).await;
        }
        Err(DaemonError::Running)
    }

    async fn schtasks(&self, arguments: &[&str]) -> Result<(), DaemonError> {
        let asked = [arguments, &["/HRESULT"]].concat();
        self.done(Program::Schtasks, &asked).await.map(|_| ())
    }

    /// What `program` answered, where it ended well.
    async fn done(&self, program: Program, arguments: &[&str]) -> Result<Ran, DaemonError> {
        let ran = self.run(program, arguments).await?;
        if ran.status == Some(0) {
            Ok(ran)
        } else {
            Err(refused(program, &ran))
        }
    }

    async fn run(&self, program: Program, arguments: &[&str]) -> Result<Ran, DaemonError> {
        let arguments = arguments.iter().map(|text| (*text).to_owned()).collect();
        Ok(self.commands.run(program, arguments, Vec::new()).await?)
    }

    fn foreign(&self, name: &Name) -> DaemonError {
        let place = match &self.manager {
            Manager::PersonTask { .. } | Manager::MachineTask => format!("\\{name}"),
            _ => self.absolute(name),
        };
        DaemonError::Foreign { place }
    }

    /// The name of the definition's file.
    fn file(&self, name: &Name) -> String {
        let ends = match &self.manager {
            Manager::Systemd(_) => "service",
            _ => "plist",
        };
        format!("{name}.{ends}")
    }

    /// The definition's file, below the root of the files.
    fn path(&self, name: &Name) -> Result<Below, DaemonError> {
        Below::new(&self.file(name)).map_err(|_| Error::Name.into())
    }

    /// The definition's file, as the manager is told of it.
    fn absolute(&self, name: &Name) -> String {
        format!("{}/{}", self.directory, self.file(name))
    }
}

/// Whether `held` is there and is not `text`, which goes in its place.
fn differs(held: Option<&String>, text: &str) -> bool {
    held.is_some_and(|held| held != text)
}

/// What `program` refused, in its own words: those of its errors, or of its
/// output where it wrote none.
fn refused(program: Program, ran: &Ran) -> DaemonError {
    let said = if ran.errors.is_empty() {
        &ran.output
    } else {
        &ran.errors
    };
    let said = String::from_utf8_lossy(said);
    DaemonError::Refused {
        program,
        status: ran.status,
        said: Quoted::excerpt(said.trim(), MOST_SAID),
    }
}
