//! What installs a program, asks after it and takes it away.

use std::fmt;
use std::time::Duration;

use lunarlight_clock::Timer;
use lunarlight_config::{Marker, Standing};
use lunarlight_files::{Below, Files, FilesErrorKind, Kept};
use lunarlight_withheld::Quoted;

use crate::commands::{Commands, Program, Ran};
use crate::daemon::{Daemon, Name, STOPS, Scope};
use crate::error::{DaemonError, Error};
use crate::manager::Manager;
use crate::state::State;
use crate::{launchd, ours, systemd, task};

/// The most bytes a definition holds. A longer one is neither written nor
/// read: it is somebody else's.
pub const MOST_DEFINITION_BYTES: usize = 65_536;

/// [`MOST_DEFINITION_BYTES`], as the files port counts them.
const MOST_DEFINITION_LENGTH: u64 = MOST_DEFINITION_BYTES as u64;

/// The most characters of what a manager said that an error keeps.
const MOST_SAID: usize = 400;

/// How long is waited between two looks at a program that was told to stop.
const PAUSE: Duration = Duration::from_millis(500);

/// How many looks a second has.
const LOOKS_A_SECOND: u32 = 2;

/// How long a program is looked at past the time it is given to stop, and how
/// long Task Scheduler is given in all, in seconds. A manager kills a program
/// that does not stop.
const PAST: u32 = 10;
const ENDS: u32 = 30;

/// What a file of a unit that is run ends in, of one that says when, and of a
/// property list.
const SERVICE: &str = "service";
const TIMER: &str = "timer";
const LIST: &str = "plist";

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
    /// The caller's, as [`Installer::adopting`] says of one without a mark.
    Earlier,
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

impl Installed {
    /// What two files of one program came to together.
    fn with(self, other: Self) -> Self {
        if self == other { self } else { Self::Replaced }
    }
}

/// One file of a program's definition.
#[derive(Clone, Copy)]
struct File<'n> {
    name: &'n Name,
    ends: &'static str,
}

impl<'n> File<'n> {
    /// The timer beside the unit `name`.
    const fn timer(name: &'n Name) -> Self {
        Self { name, ends: TIMER }
    }
}

impl fmt::Display for File<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.name, self.ends)
    }
}

/// A definition that is the owner's to write over and remove.
struct Held {
    text: String,
    /// Whether it is one the caller says an earlier version wrote.
    earlier: bool,
}

/// What installs programs with one manager, asks after them and takes them
/// away, for one owner.
///
/// A definition carries the owner's name and a digest. Under a name that has
/// a definition without them, or one somebody changed since, nothing is
/// written, stopped or removed, unless the caller says of that one that it is
/// theirs.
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
    /// What the caller knows its earlier definitions by: a name, and a line.
    earlier: Vec<(Name, String)>,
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
            earlier: Vec::new(),
        }
    }

    /// The same, taking a definition under `name` that carries no mark for
    /// the owner's own where it holds `line`: one an earlier version of the
    /// program installed, before this crate wrote them. It is replaced and
    /// removed as one with a mark is.
    ///
    /// `line` is a whole line of it, what stands before and after it apart,
    /// that nobody else's would hold: `Description=Acme's agent` in a unit,
    /// `<string>/opt/acme/agent</string>` in a property list,
    /// `<Command>C:\Acme\agent.exe</Command>` in a task, which is read in
    /// ASCII alone. A line of nothing is held by none. It may be said more
    /// than once, for lines that changed between versions, and any of those
    /// said of a name is enough.
    ///
    /// Nothing else is taken over by it: no definition under another name,
    /// none that carries the mark of another owner, no link, and none in
    /// another directory, as a package's is.
    #[must_use]
    pub fn adopting(mut self, name: Name, line: impl Into<String>) -> Self {
        self.earlier.push((name, line.into()));
        self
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
    /// One that is run [every](Daemon::every) so long is run once as it is
    /// installed, and one that is there as it is said is left to its turns.
    /// For systemd it is two files, its unit and the timer beside it.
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
        let (name, turns) = (&daemon.name, daemon.every.is_some());
        match &self.manager {
            Manager::Systemd(scope) => {
                let timer = systemd::timer(daemon, owner)?;
                self.install_unit(name, *scope, text, timer).await
            }
            Manager::Agent { .. } | Manager::Launchd => self.install_job(name, text, turns).await,
            Manager::PersonTask { .. } | Manager::MachineTask => {
                self.install_task(name, &text, turns).await
            }
        }
    }

    /// Whose the definition under `name` is, and what the manager says of
    /// the program. Between two turns of one that is run every so long it
    /// does not run, and it starts again where its turns do.
    ///
    /// # Errors
    ///
    /// Where the files or the manager refuse.
    pub async fn known(&self, name: &Name) -> Result<Known, DaemonError> {
        match &self.manager {
            Manager::Systemd(scope) => {
                let (unit, timer) = (self.file(name), File::timer(name));
                let mut state = self.unit(unit, *scope).await?;
                let whose = self.found(unit).await?.0;
                // A unit of a package lies in a directory of the system's.
                let elsewhere = whose == Whose::Nobody && self.is_elsewhere(unit, &state);
                let mut whose = if elsewhere { Whose::Foreign } else { whose };
                let turns = self.found(timer).await?.0;
                // Somebody else's timer says nothing of a unit that is ours.
                if !matches!(turns, Whose::Nobody | Whose::Foreign) {
                    state.starts = self.unit(timer, *scope).await?.starts;
                    whose = of_both(whose, turns);
                }
                Ok(Known { whose, state })
            }
            Manager::Agent { .. } | Manager::Launchd => {
                let job = self.job(name).await?;
                let list = self.file(name);
                let whose = self.found(list).await?.0;
                let foreign = job.as_ref().is_some_and(|job| self.is_elsewhere(list, job));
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
                let (unit, timer) = (self.file(name), File::timer(name));
                let held = self.held(unit).await?.is_some();
                let turns = self.turns(name, false).await?.is_some();
                if !held && !turns {
                    return Ok(false);
                }
                // The timer first: it would start the unit again.
                for (file, there) in [(timer, turns), (unit, held)] {
                    if there {
                        let named = file.to_string();
                        self.systemctl(*scope, &["disable", "--now", &named])
                            .await?;
                        self.files.remove(&path(file)?).await?;
                    }
                }
                self.systemctl(*scope, &["daemon-reload"]).await?;
            }
            Manager::Agent { .. } | Manager::Launchd => {
                let list = self.file(name);
                let Some(held) = self.held(list).await? else {
                    return Ok(false);
                };
                self.unload(name, &held).await?;
                self.files.remove(&path(list)?).await?;
            }
            Manager::PersonTask { .. } | Manager::MachineTask => {
                match self.registered(name).await?.0 {
                    Whose::Nobody => return Ok(false),
                    Whose::Ours | Whose::Earlier => {}
                    Whose::Changed | Whose::Foreign => return Err(Self::foreign(name)),
                }
                self.stop(name).await?;
                let task = format!("\\{name}");
                self.schtasks(&["/Delete", "/TN", &task, "/F"]).await?;
            }
        }
        Ok(true)
    }

    /// Writes the unit of `name`, and the `timer` beside it of one that is run
    /// every so long, and starts the one that starts the program.
    async fn install_unit(
        &self,
        name: &Name,
        scope: Scope,
        text: String,
        timer: Option<String>,
    ) -> Result<Installed, DaemonError> {
        let (unit, clock) = (self.file(name), File::timer(name));
        let (named, ticks) = (unit.to_string(), clock.to_string());
        let held = self.held(unit).await?;
        let turns = self.turns(name, timer.is_some()).await?;
        let known = self.unit(unit, scope).await?;
        if held.is_none() {
            self.hold_apart(unit, &known)?;
        }
        if timer.is_some() && turns.is_none() {
            self.hold_apart(clock, &self.unit(clock, scope).await?)?;
        }
        let changes = differs(held.as_ref(), &text);
        if let Some(turns) = &turns
            && (changes || timer.as_ref() != Some(&turns.text))
        {
            // First, as it would start the unit again.
            self.systemctl(scope, &["disable", "--now", &ticks]).await?;
            if timer.is_none() {
                self.files.remove(&path(clock)?).await?;
            }
        }
        if changes && known.running == Some(true) {
            self.systemctl(scope, &["stop", &named]).await?;
        }
        // What an earlier version had it started by is asked of the unit as
        // it stands, and so is a unit that is started by its timer from here
        // on and was started by itself.
        let begins = |held: &Held| held.earlier || (timer.is_some() && turns.is_none());
        if held.as_ref().is_some_and(begins) {
            self.systemctl(scope, &["disable", &named]).await?;
        }
        let mut installed = self.place(unit, held.as_ref(), text).await?;
        let mut starts = &named;
        if let Some(timer) = timer {
            let placed = self.place(clock, turns.as_ref(), timer).await?;
            installed = installed.with(placed);
            starts = &ticks;
        }
        self.systemctl(scope, &["daemon-reload"]).await?;
        self.systemctl(scope, &["enable", starts]).await?;
        let begin = match installed {
            Installed::Same => "start",
            Installed::New | Installed::Replaced => "restart",
        };
        self.systemctl(scope, &[begin, starts]).await?;
        Ok(installed)
    }

    /// Refuses `file`, which is not there, where systemd reads one of its name
    /// from another place: one here would hide a package's.
    fn hold_apart(&self, file: File<'_>, known: &State) -> Result<(), DaemonError> {
        match &known.place {
            Some(place) if self.is_elsewhere(file, known) => Err(DaemonError::Foreign {
                place: place.clone(),
            }),
            _ => Ok(()),
        }
    }

    /// The timer beside the unit `name`, where it is the owner's. One of
    /// somebody else's is refused where the program `needs` its own, and is
    /// left, and not looked at, where it does not.
    async fn turns(&self, name: &Name, needs: bool) -> Result<Option<Held>, DaemonError> {
        match self.held(File::timer(name)).await {
            Err(DaemonError::Foreign { .. }) if !needs => Ok(None),
            held => held,
        }
    }

    /// Writes the property list of `name` and hands it to launchd: of a
    /// program that `turns`, one that is run every so long.
    async fn install_job(
        &self,
        name: &Name,
        text: String,
        turns: bool,
    ) -> Result<Installed, DaemonError> {
        let list = self.file(name);
        let held = self.held(list).await?;
        let job = self.job(name).await?;
        if let Some(job) = &job
            && (held.is_none() || self.is_elsewhere(list, job))
        {
            let place = job.place.clone().unwrap_or_else(|| name.to_string());
            return Err(DaemonError::Foreign { place });
        }
        if let Some(held) = &held
            && held.text != text
        {
            self.unload(name, held).await?;
        }
        let installed = self.place(list, held.as_ref(), text).await?;
        let (domain, target) = (self.domain(), self.target(name));
        if installed == Installed::Same
            && let Some(job) = job
        {
            if !turns && job.running != Some(true) {
                self.begin(&target).await?;
            }
            return Ok(installed);
        }
        self.launchctl(&["enable", &target]).await?;
        self.launchctl(&["bootstrap", &domain, &self.absolute(list)])
            .await?;
        Ok(installed)
    }

    /// Registers the task `text` as `name`: of a program that `turns`, one
    /// that is run every so long.
    async fn install_task(
        &self,
        name: &Name,
        text: &str,
        turns: bool,
    ) -> Result<Installed, DaemonError> {
        let task = format!("\\{name}");
        let (whose, digest) = self.registered(name).await?;
        let installed = match whose {
            Whose::Nobody => Installed::New,
            Whose::Ours if digest == task::owned(text.as_bytes(), &self.owner) => Installed::Same,
            Whose::Ours | Whose::Earlier => Installed::Replaced,
            Whose::Changed | Whose::Foreign => return Err(Self::foreign(name)),
        };
        if installed == Installed::Same {
            if !turns && self.task(name).await?.running != Some(true) {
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

    /// Writes `text` as `file`, in place of `held`.
    async fn place(
        &self,
        file: File<'_>,
        held: Option<&Held>,
        text: String,
    ) -> Result<Installed, DaemonError> {
        let path = path(file)?;
        match held {
            Some(held) if held.text == text => return Ok(Installed::Same),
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
        Err(DaemonError::Foreign {
            place: self.absolute(file),
        })
    }

    /// What `file` holds where it is the owner's to write over and remove;
    /// nothing where there is none.
    async fn held(&self, file: File<'_>) -> Result<Option<Held>, DaemonError> {
        let place = || self.absolute(file);
        let (whose, text) = self.found(file).await?;
        match whose {
            Whose::Changed if !self.over_changes => Err(DaemonError::Changed { place: place() }),
            Whose::Foreign => Err(DaemonError::Foreign { place: place() }),
            _ => Ok(text.map(|text| Held {
                text,
                earlier: whose == Whose::Earlier,
            })),
        }
    }

    /// Whose `file` is, with its text where it is the owner's.
    async fn found(&self, file: File<'_>) -> Result<(Whose, Option<String>), DaemonError> {
        let read = match self.files.read(&path(file)?, MOST_DEFINITION_LENGTH).await {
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
            Standing::Unmarked
                if !ours::is_marked(&text) && ours::holds(&text, &self.lines(file.name)) =>
            {
                Whose::Earlier
            }
            Standing::Unmarked => return Ok((Whose::Foreign, None)),
        };
        Ok((whose, Some(text)))
    }

    /// The lines the caller knows its earlier definitions under `name` by.
    fn lines(&self, name: &Name) -> Vec<&str> {
        let said = self.earlier.iter().filter(|(of, _)| of == name);
        said.map(|(_, line)| line.as_str()).collect()
    }

    fn marker(&self) -> Result<Marker, Error> {
        match &self.manager {
            Manager::Systemd(_) => ours::unit(&self.owner),
            _ => ours::list(&self.owner),
        }
    }

    /// What systemd says of the unit `file`.
    async fn unit(&self, file: File<'_>, scope: Scope) -> Result<State, DaemonError> {
        let unit = file.to_string();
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

    /// Whether what `state` is of was read from another file than `file`.
    fn is_elsewhere(&self, file: File<'_>, state: &State) -> bool {
        state
            .place
            .as_ref()
            .is_some_and(|place| *place != self.absolute(file))
    }

    /// Has launchd let the job of `name` go, which runs as `held` says, and
    /// waits until it did, for as long as the program is given to stop: it
    /// takes no job of a name whose last one is still stopping.
    async fn unload(&self, name: &Name, held: &Held) -> Result<(), DaemonError> {
        if self.job(name).await?.is_none() {
            return Ok(());
        }
        let target = self.target(name);
        let ran = self.run(Program::Launchctl, &["bootout", &target]).await?;
        let left = |status: i32| status == 0 || LEAVING.contains(&status);
        if !ran.status.is_some_and(left) {
            return Err(refused(Program::Launchctl, &ran));
        }
        // No more than a definition of this crate's gives one.
        let given = launchd::stops_within(&held.text).min(STOPS.1);
        let waits = u32::try_from(given).unwrap_or(ENDS).saturating_add(PAST);
        for _ in 0..waits.saturating_mul(LOOKS_A_SECOND) {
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
                let whose = if digest.is_some() {
                    Whose::Ours
                } else if task::holds(&ran.output, &self.lines(name)) {
                    Whose::Earlier
                } else {
                    Whose::Foreign
                };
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
        for _ in 0..ENDS.saturating_mul(LOOKS_A_SECOND) {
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

    /// The refusal of the task `name`, which is somebody else's.
    fn foreign(name: &Name) -> DaemonError {
        DaemonError::Foreign {
            place: format!("\\{name}"),
        }
    }

    /// The file the program `name` is defined in.
    const fn file<'n>(&self, name: &'n Name) -> File<'n> {
        let ends = match &self.manager {
            Manager::Systemd(_) => SERVICE,
            _ => LIST,
        };
        File { name, ends }
    }

    /// `file`, as the manager is told of it.
    fn absolute(&self, file: File<'_>) -> String {
        format!("{}/{file}", self.directory)
    }
}

/// `file`, below the root of the files.
fn path(file: File<'_>) -> Result<Below, DaemonError> {
    Below::new(&file.to_string()).map_err(|_| Error::Name.into())
}

/// Whose two files of one program are together: what keeps either from being
/// replaced keeps both, and one that is not there says nothing.
fn of_both(one: Whose, other: Whose) -> Whose {
    [Whose::Foreign, Whose::Changed, Whose::Earlier]
        .into_iter()
        .find(|whose| [one, other].contains(whose))
        .unwrap_or(Whose::Ours)
}

/// Whether `held` is there and is not `text`, which goes in its place.
fn differs(held: Option<&Held>, text: &str) -> bool {
    held.is_some_and(|held| held.text != text)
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
