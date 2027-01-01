//! A program installed, asked after and removed with each manager, over files
//! in memory and commands that answer as each test says.

#[cfg(test)]
mod installer {
    use std::future::Future;
    use std::time::Duration;

    use lunarlight_daemon::{
        Commands as _, Daemon, DaemonError, Error, Installed, Installer, Known, Manager, Name,
        Program, Restart, Scope, State, Whose, launchd, systemd, task,
    };
    use lunarlight_files::{Below, Files as _, FilesError, FilesErrorKind, Kept};
    use lunarlight_testkit::{Fails, FakeCommands, FakeFiles, StoppedTimer, answered, sendable};

    mod tasks;

    mod agents;

    const UNITS: &str = "/home/ann/.config/systemd/user";
    const AGENTS: &str = "/Users/ann/Library/LaunchAgents";
    const TASKS: &str = r"C:\Windows\System32\Tasks";

    /// What `systemctl show` is asked of a person's unit.
    const SHOW: &str = "systemctl --user show --property ActiveState,ExecMainExitTimestampMonotonic,ExecMainStatus,FragmentPath,UnitFileState -- acme.service";

    /// What `systemctl show` says of a unit nobody has.
    const NO_UNIT: &str = "ActiveState=inactive\nExecMainStatus=0\nFragmentPath=\nUnitFileState=\n";

    /// What it says of the person's unit that runs.
    const RUNS: &str =
        "ActiveState=active\nFragmentPath=/home/ann/.config/systemd/user/acme.service\n";

    /// What `launchctl print` ends with where it knows no such job.
    const NO_JOB: i32 = 113;

    /// What `schtasks` ends with, as a status of Unix writes it, where there
    /// is no such task, and where the task does not run.
    const NO_TASK: i32 = -2_147_024_894;
    const NOT_RUNNING: i32 = -2_147_216_629;

    #[derive(Default)]
    struct Machine {
        files: FakeFiles,
        commands: FakeCommands,
        timer: StoppedTimer,
    }

    type Over = Installer<FakeFiles, FakeCommands, StoppedTimer>;

    impl Machine {
        fn installer(&self, manager: Manager, directory: &str) -> Over {
            Installer::new(
                manager,
                owner(),
                self.files.clone(),
                directory,
                self.commands.clone(),
                self.timer.clone(),
            )
        }

        fn units(&self) -> Over {
            self.installer(Manager::Systemd(Scope::User), UNITS)
        }

        fn agents(&self) -> Over {
            self.installer(Manager::Agent { user: 501 }, AGENTS)
        }

        fn tasks(&self) -> Over {
            let person = r"ACME\ann".to_owned();
            self.installer(Manager::PersonTask { person }, TASKS)
        }

        fn ran<F: Future>(&self, work: F) -> F::Output {
            self.timer.ran(work).unwrap()
        }

        fn holds(&self, path: &str, text: impl AsRef<[u8]>) {
            let path = Below::new(path).unwrap();
            self.files
                .hold_file(&path, text.as_ref(), Kept::SHARED)
                .unwrap();
        }

        fn text(&self, path: &str) -> String {
            let path = Below::new(path).unwrap();
            let read = answered(self.files.read(&path, 1 << 20)).unwrap();
            String::from_utf8(read.unwrap().unwrap()).unwrap()
        }

        /// Answers so many calls that each did what was asked.
        fn does(&self, calls: usize) {
            for _ in 0..calls {
                self.commands.answer(0, "");
            }
        }
    }

    fn owner() -> Name {
        Name::new("acme-setup").unwrap()
    }

    fn name() -> Name {
        Name::new("acme").unwrap()
    }

    fn daemon() -> Daemon {
        Daemon::new(name(), "/opt/acme/agent").arguments(["serve"])
    }

    fn on_windows() -> Daemon {
        Daemon::new(name(), r"C:\Acme\agent.exe").arguments(["serve"])
    }

    fn unit() -> String {
        systemd::unit(&daemon(), &owner(), Scope::User).unwrap()
    }

    fn list() -> String {
        launchd::property_list(&daemon(), &owner(), Scope::User).unwrap()
    }

    fn xml() -> String {
        task::task(&on_windows(), &owner(), task::For::Person(r"ACME\ann")).unwrap()
    }

    /// What `launchctl print` says of a job read from `place`.
    fn job(place: &str, state: &str) -> String {
        format!(
            "gui/501/acme = {{\n\tpath = {place}\n\tstate = {state}\n\tlast exit code = 1\n}}\n"
        )
    }

    /// The row `schtasks` writes of a task whose last result is `last`.
    fn row(last: i64) -> String {
        format!("\"PC\",\"\\acme\",\"N/A\",\"Wordt uitgevoerd\",\"x\",\"y\",\"{last}\",\"z\"\r\n")
    }

    #[test]
    fn a_unit_is_written_read_and_started() {
        let machine = Machine::default();
        machine.commands.answer(0, NO_UNIT);
        machine.does(3);
        let installed = machine.ran(machine.units().install(&daemon()));
        assert_eq!(installed, Ok(Installed::New));
        assert_eq!(machine.text("acme.service"), unit());
        let at = Below::new("acme.service").unwrap();
        assert_eq!(machine.files.kept(&at), Some(Kept::SHARED));
        assert_eq!(
            machine.commands.take_asked(),
            [
                SHOW,
                "systemctl --user daemon-reload",
                "systemctl --user enable acme.service",
                "systemctl --user restart acme.service",
            ]
        );
    }

    #[test]
    fn a_unit_that_is_there_is_left_running_and_one_that_differs_is_started_again() {
        let machine = Machine::default();
        machine.holds("acme.service", unit());
        machine.commands.answer(0, RUNS);
        machine.does(3);
        let same = machine.ran(machine.units().install(&daemon()));
        assert_eq!(same, Ok(Installed::Same));
        let last = machine.commands.take_asked().pop();
        assert_eq!(last.unwrap(), "systemctl --user start acme.service");
        let at = Below::new("acme.service").unwrap();
        assert_eq!(machine.files.writes(&at), 0);

        machine.commands.answer(0, RUNS);
        machine.does(4);
        let changed = daemon().restart(Restart::Always);
        let replaced = machine.ran(machine.units().install(&changed));
        assert_eq!(replaced, Ok(Installed::Replaced));
        assert_eq!(
            machine.commands.take_asked(),
            [
                SHOW,
                "systemctl --user stop acme.service",
                "systemctl --user daemon-reload",
                "systemctl --user enable acme.service",
                "systemctl --user restart acme.service",
            ]
        );
        let text = machine.text("acme.service");
        assert!(text.contains("\nRestart=always\n"), "{text}");
    }

    #[test]
    fn a_unit_replaced_half_way_does_not_go_on_as_it_was() {
        let machine = Machine::default();
        machine.holds("acme.service", unit());
        let changed = daemon().restart(Restart::Always);
        // One that cannot be stopped keeps its definition.
        machine.commands.answer(0, RUNS);
        machine.commands.answer(1, "Access denied");
        let kept = machine.ran(machine.units().install(&changed));
        assert_eq!(kept.unwrap_err().kind(), "refused");
        assert_eq!(machine.text("acme.service"), unit());

        machine.commands.answer(0, RUNS);
        machine.does(1);
        machine.commands.answer(1, "Failed to reload");
        let half = machine.ran(machine.units().install(&changed));
        assert_eq!(half.unwrap_err().kind(), "refused");
        // The file says the new one, and the old one is stopped already.
        let asked = machine.commands.take_asked();
        assert_eq!(asked[3], "systemctl --user stop acme.service");
        machine.commands.answer(0, NO_UNIT);
        machine.does(3);
        let again = machine.ran(machine.units().install(&changed));
        assert_eq!(again, Ok(Installed::Same));
        let last = machine.commands.take_asked().pop();
        assert_eq!(last.unwrap(), "systemctl --user start acme.service");
    }

    #[test]
    fn the_machine_s_own_units_are_asked_for_with_no_person() {
        let machine = Machine::default();
        machine.commands.answer(0, NO_UNIT);
        machine.does(3);
        let units = machine.installer(Manager::Systemd(Scope::Machine), "/etc/systemd/system");
        let daemon = daemon().account("acme");
        assert_eq!(machine.ran(units.install(&daemon)), Ok(Installed::New));
        assert_eq!(machine.commands.take_asked()[1], "systemctl daemon-reload");
        let text = machine.text("acme.service");
        assert!(text.contains("\nUser=acme\n"), "{text}");
        assert!(text.contains("\nWantedBy=multi-user.target\n"), "{text}");
    }

    #[test]
    fn a_unit_a_package_brought_is_not_hidden() {
        let machine = Machine::default();
        let place = "/usr/lib/systemd/user/acme.service";
        let shown = format!("ActiveState=active\nFragmentPath={place}\n");
        let foreign = DaemonError::Foreign {
            place: place.to_owned(),
        };
        machine.commands.answer(0, shown.clone());
        let units = machine.units();
        assert_eq!(machine.ran(units.install(&daemon())), Err(foreign));
        assert_eq!(machine.files.paths(), Vec::<String>::new());
        machine.commands.answer(0, shown);
        let known = machine.ran(units.known(&name())).unwrap();
        assert_eq!(
            (known.whose, known.state.running),
            (Whose::Foreign, Some(true))
        );

        // One of its own that systemd has not forgotten yet is in no way.
        machine
            .commands
            .answer(0, format!("FragmentPath={UNITS}/acme.service\n"));
        machine.does(3);
        assert_eq!(machine.ran(units.install(&daemon())), Ok(Installed::New));
    }

    #[test]
    fn what_is_somebody_else_s_is_neither_written_nor_removed() {
        let machine = Machine::default();
        let units = machine.units();
        let place = format!("{UNITS}/acme.service");
        let foreign = DaemonError::Foreign {
            place: place.clone(),
        };
        let other = Name::new("other").unwrap();
        for theirs in [
            "[Unit]\nDescription=theirs\n".to_owned().into_bytes(),
            systemd::unit(&daemon(), &other, Scope::User)
                .unwrap()
                .into_bytes(),
            vec![0xff, 0xfe],
            vec![b'x'; lunarlight_daemon::MOST_DEFINITION_BYTES + 1],
        ] {
            machine.holds("acme.service", &theirs);
            assert_eq!(machine.ran(units.install(&daemon())), Err(foreign.clone()));
            assert_eq!(machine.ran(units.remove(&name())), Err(foreign.clone()));
            machine.commands.answer(0, NO_UNIT);
            let known = machine.ran(units.known(&name())).unwrap();
            assert_eq!(known.whose, Whose::Foreign);
        }
        assert_eq!(
            machine.commands.take_asked().len(),
            4,
            "nothing but `show` was run"
        );

        // A link there is somebody's, as one that masks a unit is.
        let at = Below::new("acme.service").unwrap();
        let link = FilesError::new(FilesErrorKind::Escaped, &at, "a link");
        machine.files.fail_reads(&at, Fails::Always, link);
        assert_eq!(machine.ran(units.remove(&name())), Err(foreign));
        machine.files.mend();
        // Another refusal says nothing of whose it is.
        let refused = FilesError::new(FilesErrorKind::Refused, &at, "Permission denied");
        machine
            .files
            .fail_reads(&at, Fails::Always, refused.clone());
        let removed = machine.ran(units.remove(&name()));
        assert_eq!(removed, Err(DaemonError::Files(refused)));
    }

    #[test]
    fn a_unit_somebody_makes_in_the_same_moment_is_theirs() {
        let machine = Machine::default();
        machine.commands.answer(0, NO_UNIT);
        let at = Below::new("acme.service").unwrap();
        machine.files.after_read(&at, |files| {
            let at = Below::new("acme.service").unwrap();
            files.hold_file(&at, b"theirs", Kept::SHARED).unwrap();
        });
        let place = format!("{UNITS}/acme.service");
        let installed = machine.ran(machine.units().install(&daemon()));
        assert_eq!(installed, Err(DaemonError::Foreign { place }));
        assert_eq!(machine.text("acme.service"), "theirs");
    }

    #[test]
    fn a_unit_changed_by_hand_is_kept_unless_the_caller_says_otherwise() {
        let machine = Machine::default();
        machine.holds("acme.service", format!("{}Nice=5\n", unit()));
        let units = machine.units();
        let place = format!("{UNITS}/acme.service");
        let changed = Err(DaemonError::Changed { place });
        assert_eq!(machine.ran(units.install(&daemon())), changed);
        assert_eq!(
            machine.ran(units.remove(&name())).unwrap_err().kind(),
            "changed"
        );
        machine.commands.answer(0, NO_UNIT);
        let known = machine.ran(units.known(&name())).unwrap();
        assert_eq!(known.whose, Whose::Changed);
        assert_eq!(machine.commands.take_asked(), [SHOW]);

        machine.commands.answer(0, NO_UNIT);
        machine.does(3);
        let units = machine.units().replacing_changes(true);
        let replaced = machine.ran(units.install(&daemon()));
        assert_eq!(replaced, Ok(Installed::Replaced));
        assert_eq!(machine.text("acme.service"), unit());
    }

    #[test]
    fn a_unit_is_stopped_and_taken_away() {
        let machine = Machine::default();
        let units = machine.units();
        assert_eq!(machine.ran(units.remove(&name())), Ok(false));
        machine.holds("acme.service", unit());
        machine.does(2);
        assert_eq!(machine.ran(units.remove(&name())), Ok(true));
        assert_eq!(machine.files.paths(), Vec::<String>::new());
        assert_eq!(
            machine.commands.take_asked(),
            [
                "systemctl --user disable --now acme.service",
                "systemctl --user daemon-reload",
            ]
        );
    }

    #[test]
    fn what_a_manager_refuses_is_said_and_a_definition_stays_to_go_on_from() {
        let machine = Machine::default();
        machine.commands.answer(0, NO_UNIT);
        machine.commands.answer(0, "");
        machine
            .commands
            .answer(1, "Failed to connect to bus: No medium found\n");
        let refused = machine.ran(machine.units().install(&daemon())).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "`systemctl` refused with 1: Failed to connect to bus: No medium found"
        );
        machine.commands.answer(0, NO_UNIT);
        machine.does(3);
        let again = machine.ran(machine.units().install(&daemon()));
        assert_eq!(again, Ok(Installed::Same));

        // What it wrote to its output is said where it wrote no error.
        let ran = lunarlight_daemon::Ran {
            status: None,
            output: b"killed".to_vec(),
            errors: Vec::new(),
        };
        machine.commands.answer_with(ran);
        let refused = machine.ran(machine.units().known(&name())).unwrap_err();
        assert_eq!(refused.to_string(), "`systemctl` refused: killed");
        // And a program that is not there is another matter.
        let missing = machine.ran(machine.units().known(&name())).unwrap_err();
        assert_eq!(missing.kind(), "commands");
    }

    #[test]
    fn a_definition_as_long_as_is_read_is_written() {
        let machine = Machine::default();
        machine.commands.answer(0, NO_UNIT);
        machine.does(3);
        let most = lunarlight_daemon::MOST_DEFINITION_BYTES;
        let of = |length: usize| daemon().arguments(["x".repeat(length)]);
        let length = |length| {
            let unit = systemd::unit(&of(length), &owner(), Scope::User);
            unit.unwrap().len()
        };
        let longest = most - length(1) + 1;
        assert_eq!(length(longest), most);
        let written = machine.ran(machine.units().install(&of(longest)));
        assert_eq!(written, Ok(Installed::New));
    }

    #[test]
    fn a_definition_longer_than_is_read_is_not_written() {
        let machine = Machine::default();
        let long = daemon().arguments(["x".repeat(lunarlight_daemon::MOST_DEFINITION_BYTES)]);
        let refused = machine.ran(machine.units().install(&long));
        let length = DaemonError::Definition(Error::Unwritable { what: "length" });
        assert_eq!(refused, Err(length));
        assert_eq!(machine.commands.take_asked(), Vec::<String>::new());
    }

    /// What `systemctl show` is asked of the timer beside the unit.
    fn show_timer() -> String {
        SHOW.replace("acme.service", "acme.timer")
    }

    fn every_minute() -> Daemon {
        daemon().every(Duration::from_mins(1))
    }

    fn timer() -> String {
        systemd::timer(&every_minute(), &owner()).unwrap().unwrap()
    }

    fn once() -> String {
        systemd::unit(&every_minute(), &owner(), Scope::User).unwrap()
    }

    #[test]
    fn a_program_run_every_minute_is_a_unit_and_the_timer_that_starts_it() {
        let machine = Machine::default();
        for _ in 0..2 {
            machine.commands.answer(0, NO_UNIT);
        }
        machine.does(3);
        let installed = machine.ran(machine.units().install(&every_minute()));
        assert_eq!(installed, Ok(Installed::New));
        assert_eq!(machine.text("acme.service"), once());
        assert_eq!(machine.text("acme.timer"), timer());
        assert_eq!(
            machine.commands.take_asked(),
            [
                SHOW,
                &show_timer(),
                "systemctl --user daemon-reload",
                "systemctl --user enable acme.timer",
                "systemctl --user restart acme.timer",
            ]
        );

        // There as it is said, it is left to its turns.
        machine.commands.answer(0, NO_UNIT);
        machine.does(3);
        let same = machine.ran(machine.units().install(&every_minute()));
        assert_eq!(same, Ok(Installed::Same));
        assert_eq!(
            machine.commands.take_asked()[3],
            "systemctl --user start acme.timer"
        );

        // It is asked of the unit whether it runs, and of the timer whether
        // it is started.
        machine.commands.answer(0, NO_UNIT);
        machine.commands.answer(0, "UnitFileState=enabled\n");
        let known = machine.ran(machine.units().known(&name())).unwrap();
        assert_eq!(known.whose, Whose::Ours);
        let state = (known.state.running, known.state.starts);
        assert_eq!(state, (Some(false), Some(true)));
        assert_eq!(machine.commands.take_asked(), [SHOW, &show_timer()]);

        machine.does(3);
        assert_eq!(machine.ran(machine.units().remove(&name())), Ok(true));
        assert_eq!(machine.files.paths(), Vec::<String>::new());
        assert_eq!(
            machine.commands.take_asked(),
            [
                "systemctl --user disable --now acme.timer",
                "systemctl --user disable --now acme.service",
                "systemctl --user daemon-reload",
            ]
        );
    }

    #[test]
    fn a_program_goes_from_kept_running_to_its_turns_and_back() {
        let machine = Machine::default();
        machine.holds("acme.service", unit());
        machine.commands.answer(0, RUNS);
        machine.commands.answer(0, NO_UNIT);
        machine.does(5);
        let turned = machine.ran(machine.units().install(&every_minute()));
        assert_eq!(turned, Ok(Installed::Replaced));
        assert_eq!(machine.text("acme.service"), once());
        assert_eq!(
            machine.commands.take_asked()[2..],
            [
                "systemctl --user stop acme.service",
                "systemctl --user disable acme.service",
                "systemctl --user daemon-reload",
                "systemctl --user enable acme.timer",
                "systemctl --user restart acme.timer",
            ]
        );

        machine.commands.answer(0, NO_UNIT);
        machine.does(4);
        let back = machine.ran(machine.units().install(&daemon()));
        assert_eq!(back, Ok(Installed::Replaced));
        assert_eq!(machine.files.paths(), ["acme.service"]);
        assert_eq!(
            machine.commands.take_asked()[1..],
            [
                "systemctl --user disable --now acme.timer",
                "systemctl --user daemon-reload",
                "systemctl --user enable acme.service",
                "systemctl --user restart acme.service",
            ]
        );
    }

    #[test]
    fn turns_that_change_are_told_to_the_timer_alone() {
        let machine = Machine::default();
        machine.holds("acme.service", once());
        machine.holds("acme.timer", timer());
        machine.commands.answer(0, NO_UNIT);
        machine.does(4);
        let hourly = daemon().every(Duration::from_hours(1));
        let replaced = machine.ran(machine.units().install(&hourly));
        assert_eq!(replaced, Ok(Installed::Replaced));
        let at = Below::new("acme.service").unwrap();
        assert_eq!(machine.files.writes(&at), 0);
        assert!(machine.text("acme.timer").contains("UnitActiveSec=3600\n"));
        assert_eq!(
            machine.commands.take_asked()[1],
            "systemctl --user disable --now acme.timer"
        );
    }

    #[test]
    fn a_timer_of_somebody_else_s_is_in_the_way_of_turns_alone() {
        let machine = Machine::default();
        machine.holds("acme.service", unit());
        machine.holds("acme.timer", "[Timer]\nOnCalendar=daily\n");
        let units = machine.units();
        let place = format!("{UNITS}/acme.timer");
        let refused = machine.ran(units.install(&every_minute()));
        assert_eq!(refused, Err(DaemonError::Foreign { place }));
        machine.commands.answer(0, RUNS);
        machine.does(3);
        assert_eq!(machine.ran(units.install(&daemon())), Ok(Installed::Same));
        machine.commands.answer(0, RUNS);
        let known = machine.ran(units.known(&name())).unwrap();
        assert_eq!(known.whose, Whose::Ours);
        machine.does(2);
        assert_eq!(machine.ran(units.remove(&name())), Ok(true));
        assert_eq!(machine.files.paths(), ["acme.timer"]);
        assert_eq!(machine.ran(units.remove(&name())), Ok(false));

        // As is one a package brought.
        let machine = Machine::default();
        let place = "/usr/lib/systemd/user/acme.timer";
        machine.commands.answer(0, NO_UNIT);
        machine
            .commands
            .answer(0, format!("FragmentPath={place}\n"));
        let hidden = machine.ran(machine.units().install(&every_minute()));
        let place = place.to_owned();
        assert_eq!(hidden, Err(DaemonError::Foreign { place }));
        assert_eq!(machine.files.paths(), Vec::<String>::new());
    }

    #[test]
    fn what_is_known_of_two_files_is_what_keeps_either() {
        let units = [
            (once(), timer(), Whose::Ours),
            (once(), format!("{}Nice=5\n", timer()), Whose::Changed),
            (format!("{}Nice=5\n", once()), timer(), Whose::Changed),
            ("theirs".to_owned(), timer(), Whose::Foreign),
        ];
        for (unit, timer, whose) in units {
            let machine = Machine::default();
            machine.holds("acme.service", unit);
            machine.holds("acme.timer", timer);
            for _ in 0..2 {
                machine.commands.answer(0, NO_UNIT);
            }
            let known = machine.ran(machine.units().known(&name())).unwrap();
            assert_eq!(known.whose, whose);
        }
        // A timer whose unit is gone is still the owner's to take away.
        let machine = Machine::default();
        machine.holds("acme.timer", timer());
        machine.does(2);
        assert_eq!(machine.ran(machine.units().remove(&name())), Ok(true));
        assert_eq!(machine.files.paths(), Vec::<String>::new());
    }

    /// A unit an earlier version of the program wrote.
    const EARLIER: &str =
        "[Unit]\nDescription=Acme's agent\n\n[Service]\nExecStart=/opt/acme/agent\n";

    #[test]
    fn a_unit_from_before_is_replaced_and_removed_where_the_caller_says_it_is_its_own() {
        let machine = Machine::default();
        machine.holds("acme.service", EARLIER);
        let units = machine
            .units()
            .adopting(name(), "Description=Acme")
            .adopting(name(), " Description=Acme's agent ");
        machine.commands.answer(0, RUNS);
        let known = machine.ran(units.known(&name())).unwrap();
        assert_eq!(known.whose, Whose::Earlier);

        machine.commands.answer(0, RUNS);
        machine.does(5);
        let replaced = machine.ran(units.install(&daemon()));
        assert_eq!(replaced, Ok(Installed::Replaced));
        assert_eq!(machine.text("acme.service"), unit());
        assert_eq!(
            machine.commands.take_asked()[2..4],
            [
                "systemctl --user stop acme.service",
                "systemctl --user disable acme.service",
            ]
        );

        machine.holds("acme.service", EARLIER);
        machine.does(2);
        assert_eq!(machine.ran(units.remove(&name())), Ok(true));
        assert_eq!(machine.files.paths(), Vec::<String>::new());
    }

    #[test]
    fn nothing_else_is_taken_over_as_from_before() {
        let other = Name::new("other").unwrap();
        let theirs = systemd::unit(&daemon().described("Acme's agent"), &other, Scope::User);
        for (held, of, line) in [
            (EARLIER.to_owned(), name(), "Description=Acme"),
            (EARLIER.to_owned(), name(), ""),
            (
                EARLIER.to_owned(),
                other.clone(),
                "Description=Acme's agent",
            ),
            (theirs.unwrap(), name(), "Description=Acme's agent"),
        ] {
            let machine = Machine::default();
            machine.holds("acme.service", &held);
            let units = machine.units().adopting(of, line);
            let refused = machine.ran(units.install(&daemon())).unwrap_err();
            assert_eq!(refused.kind(), "foreign", "{line}");
            let kept = machine.ran(units.remove(&name())).unwrap_err();
            assert_eq!(kept.kind(), "foreign", "{line}");
            assert_eq!(machine.text("acme.service"), held);
        }
    }

    #[test]
    fn a_job_and_a_task_from_before_are_replaced_too() {
        let machine = Machine::default();
        let line = "<string>/opt/acme/agent</string>";
        machine.holds("acme.plist", format!("<plist>\n  {line}\n</plist>\n"));
        machine.commands.answer(NO_JOB, "");
        machine.commands.answer(NO_JOB, "");
        machine.does(2);
        let agents = machine.agents().adopting(name(), line);
        let replaced = machine.ran(agents.install(&daemon()));
        assert_eq!(replaced, Ok(Installed::Replaced));
        assert_eq!(machine.text("acme.plist"), list());

        // `schtasks` may write a task in two bytes for each letter.
        let line = r"<Command>C:\Acme\agent.exe</Command>";
        let task = format!("<Task>\r\n  {line}\r\n</Task>");
        let wide: Vec<u8> = task.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let tasks = machine.tasks().adopting(name(), line);
        machine.commands.answer(0, wide.clone());
        machine.commands.answer(NOT_RUNNING, "");
        machine.commands.answer(0, row(0));
        machine.does(2);
        let replaced = machine.ran(tasks.install(&on_windows()));
        assert_eq!(replaced, Ok(Installed::Replaced));
        machine.commands.answer(0, wide.clone());
        machine.commands.answer(NOT_RUNNING, "");
        machine.commands.answer(0, row(0));
        machine.does(1);
        assert_eq!(machine.ran(tasks.remove(&name())), Ok(true));

        // Not without the caller's word, nor one that carries a mark.
        machine.commands.answer(0, wide);
        let refused = machine.ran(machine.tasks().remove(&name()));
        assert_eq!(refused.unwrap_err().kind(), "foreign");
        let other = Name::new("other").unwrap();
        let marked = task::task(&on_windows(), &other, task::For::Machine).unwrap();
        machine.commands.answer(0, marked);
        let refused = machine.ran(tasks.remove(&name()));
        assert_eq!(refused.unwrap_err().kind(), "foreign");
    }

    #[test]
    fn a_job_and_a_task_that_wait_for_their_turn_are_left_to_it() {
        let machine = Machine::default();
        let list = launchd::property_list(&every_minute(), &owner(), Scope::User).unwrap();
        machine.holds("acme.plist", list);
        let place = format!("{AGENTS}/acme.plist");
        machine.commands.answer(0, job(&place, "not running"));
        let same = machine.ran(machine.agents().install(&every_minute()));
        assert_eq!(same, Ok(Installed::Same));

        let daemon = on_windows().every(Duration::from_mins(1));
        let person = task::For::Person(r"ACME\ann");
        let text = task::task(&daemon, &owner(), person).unwrap();
        machine.commands.answer(0, text);
        let same = machine.ran(machine.tasks().install(&daemon));
        assert_eq!(same, Ok(Installed::Same));
        assert_eq!(machine.commands.take_asked().len(), 2);
    }

    #[test]
    fn a_job_is_waited_for_as_long_as_it_is_given_to_stop() {
        let place = format!("{AGENTS}/acme.plist");
        let given = |seconds| {
            let daemon = daemon().stops_within(Duration::from_secs(seconds));
            launchd::property_list(&daemon, &owner(), Scope::User).unwrap()
        };
        let endless = "<plist>\nacme\n<key>ExitTimeOut</key><integer>3600</integer>\n</plist>";
        for (list, looks) in [
            (given(5), 30),
            (given(90), 200),
            // One from before that gives longer is given no more than that.
            (endless.to_owned(), 200),
        ] {
            let machine = Machine::default();
            machine.holds("acme.plist", list);
            machine.commands.answer(0, job(&place, "running"));
            machine.does(1);
            for _ in 0..looks {
                machine.commands.answer(0, job(&place, "running"));
            }
            let agents = machine.agents().adopting(name(), "acme");
            let removed = machine.ran(agents.remove(&name()));
            assert_eq!(removed, Err(DaemonError::Running));
            assert_eq!(machine.commands.left(), 0);
        }
    }

    #[test]
    fn a_program_nobody_installed_is_nobody_s() {
        let machine = Machine::default();
        let nobody = |state| {
            Ok(Known {
                whose: Whose::Nobody,
                state,
            })
        };
        machine.commands.answer(0, NO_UNIT);
        let stopped = State {
            running: Some(false),
            ..State::default()
        };
        assert_eq!(machine.ran(machine.units().known(&name())), nobody(stopped));
        machine.commands.answer(112, "Could not find domain");
        let known = machine.ran(machine.agents().known(&name()));
        assert_eq!(known, nobody(State::default()));
        machine.commands.answer(NO_TASK, "");
        let known = machine.ran(machine.tasks().known(&name()));
        assert_eq!(known, nobody(State::default()));
    }

    #[test]
    fn a_program_that_runs_is_known_with_what_its_manager_says() {
        let machine = Machine::default();
        machine.holds("acme.plist", list());
        let place = format!("{AGENTS}/acme.plist");
        machine.commands.answer(0, job(&place, "running"));
        let known = machine.ran(machine.agents().known(&name())).unwrap();
        assert_eq!(known.whose, Whose::Ours);
        let state = State {
            running: Some(true),
            starts: Some(true),
            last_exit: Some(1),
            place: Some(place),
        };
        assert_eq!(known.state, state);
    }

    #[test]
    fn no_port_is_shown_and_every_wait_may_move_thread() {
        let machine = Machine::default();
        let units = machine.units();
        let shown = format!("{units:?}");
        assert_eq!(
            shown,
            format!(
                "Installer {{ manager: Systemd(User), owner: \"acme-setup\", directory: \"{UNITS}\", .. }}"
            )
        );
        machine.commands.answer(0, NO_UNIT);
        machine.does(3);
        let installed = machine.ran(sendable(units.install(&daemon())));
        assert_eq!(installed, Ok(Installed::New));
        machine.does(2);
        assert_eq!(machine.ran(sendable(units.remove(&name()))), Ok(true));
        // The port is the one a caller may ask itself.
        let ran = machine.ran(
            machine
                .commands
                .run(Program::Systemctl, Vec::new(), Vec::new()),
        );
        assert!(ran.is_err(), "no answer is left");
    }
}
