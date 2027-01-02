//! An agent, and a job of the system, handed to launchd.

use super::*;

#[test]
fn an_agent_is_written_and_handed_to_launchd() {
    let machine = Machine::default();
    machine.commands.answer(NO_JOB, "Could not find service");
    machine.does(2);
    let installed = machine.ran(machine.agents().install(&daemon()));
    assert_eq!(installed, Ok(Installed::New));
    assert_eq!(machine.text("acme.plist"), list());
    assert_eq!(
        machine.commands.take_asked(),
        [
            "launchctl print gui/501/acme".to_owned(),
            "launchctl enable gui/501/acme".to_owned(),
            format!("launchctl bootstrap gui/501 {AGENTS}/acme.plist"),
        ]
    );
}

#[test]
fn an_agent_that_is_there_is_left_and_one_that_differs_is_stopped_first() {
    let machine = Machine::default();
    machine.holds("acme.plist", list());
    let place = format!("{AGENTS}/acme.plist");
    machine.commands.answer(0, job(&place, "running"));
    let same = machine.ran(machine.agents().install(&daemon()));
    assert_eq!(same, Ok(Installed::Same));
    assert_eq!(machine.commands.take_asked().len(), 1);

    for state in ["running", "running"] {
        machine.commands.answer(0, job(&place, state));
    }
    machine.commands.answer(36, "Operation now in progress");
    machine.commands.answer(0, job(&place, "not running"));
    machine.commands.answer(NO_JOB, "");
    machine.does(2);
    let changed = daemon().restart(Restart::Never);
    let replaced = machine.ran(machine.agents().install(&changed));
    assert_eq!(replaced, Ok(Installed::Replaced));
    assert_eq!(
        machine.commands.take_asked()[2..6],
        [
            "launchctl bootout gui/501/acme",
            "launchctl print gui/501/acme",
            "launchctl print gui/501/acme",
            "launchctl enable gui/501/acme",
        ]
    );
    assert_eq!(machine.timer.waits(), [Duration::from_millis(500)]);
}

#[test]
fn an_agent_that_is_there_and_does_not_run_is_started() {
    let machine = Machine::default();
    machine.holds("acme.plist", list());
    let place = format!("{AGENTS}/acme.plist");
    // One that began in between is as good.
    for status in [0, 37] {
        machine.commands.answer(0, job(&place, "not running"));
        machine.commands.answer(status, "");
        let same = machine.ran(machine.agents().install(&daemon()));
        assert_eq!(same, Ok(Installed::Same));
        let last = machine.commands.take_asked().pop();
        assert_eq!(last.unwrap(), "launchctl kickstart gui/501/acme");
    }
    machine.commands.answer(0, job(&place, "not running"));
    machine.commands.answer(1, "Operation not permitted");
    let refused = machine.ran(machine.agents().install(&daemon()));
    assert_eq!(refused.unwrap_err().kind(), "refused");
}

#[test]
fn an_agent_that_does_not_stop_keeps_the_definition_it_runs_by() {
    let machine = Machine::default();
    machine.holds("acme.plist", list());
    let place = format!("{AGENTS}/acme.plist");
    for _ in 0..2 {
        machine.commands.answer(0, job(&place, "running"));
    }
    machine.commands.answer(1, "Operation not permitted");
    let changed = daemon().restart(Restart::Never);
    let refused = machine.ran(machine.agents().install(&changed));
    assert_eq!(refused.unwrap_err().kind(), "refused");
    assert_eq!(machine.text("acme.plist"), list());
}

#[test]
fn a_job_launchd_read_from_another_file_is_somebody_else_s() {
    let machine = Machine::default();
    let place = "/Library/LaunchAgents/acme.plist";
    let foreign = DaemonError::Foreign {
        place: place.to_owned(),
    };
    let agents = machine.agents();
    for _ in 0..2 {
        machine.commands.answer(0, job(place, "running"));
        let installed = machine.ran(agents.install(&daemon()));
        assert_eq!(installed, Err(foreign.clone()));
        // Nor where a file of the owner's stands beside it.
        machine.holds("acme.plist", list());
    }
    machine.commands.answer(0, job(place, "running"));
    let known = machine.ran(agents.known(&name())).unwrap();
    assert_eq!(known.whose, Whose::Foreign);

    // One that lost its file is no owner's, whatever its path says.
    assert_eq!(
        machine.files.take_away(&Below::new("acme.plist").unwrap()),
        Ok(true)
    );
    machine.commands.answer(0, "x = {\n}\n");
    let nameless = machine.ran(agents.install(&daemon()));
    let place = "acme".to_owned();
    assert_eq!(nameless, Err(DaemonError::Foreign { place }));
}

#[test]
fn an_agent_is_stopped_and_taken_away() {
    let machine = Machine::default();
    let agents = machine.agents();
    assert_eq!(machine.ran(agents.remove(&name())), Ok(false));
    machine.holds("acme.plist", list());
    let place = format!("{AGENTS}/acme.plist");
    machine.commands.answer(0, job(&place, "running"));
    machine.does(1);
    machine.commands.answer(NO_JOB, "");
    assert_eq!(machine.ran(agents.remove(&name())), Ok(true));
    assert_eq!(machine.files.paths(), Vec::<String>::new());

    // One launchd does not hold is a file alone.
    machine.holds("acme.plist", list());
    machine.commands.answer(NO_JOB, "");
    assert_eq!(machine.ran(agents.remove(&name())), Ok(true));
    assert_eq!(machine.files.paths(), Vec::<String>::new());
}

#[test]
fn an_agent_that_does_not_stop_or_is_not_let_go_keeps_its_file() {
    let machine = Machine::default();
    machine.holds("acme.plist", list());
    let place = format!("{AGENTS}/acme.plist");
    machine.commands.answer(0, job(&place, "running"));
    machine.commands.answer(1, "Operation not permitted");
    let agents = machine.agents();
    let refused = machine.ran(agents.remove(&name())).unwrap_err();
    assert_eq!(refused.kind(), "refused");

    machine.commands.answer(0, job(&place, "running"));
    machine.does(1);
    for _ in 0..60 {
        machine.commands.answer(0, job(&place, "running"));
    }
    let removed = machine.ran(agents.remove(&name()));
    assert_eq!(removed, Err(DaemonError::Running));
    assert_eq!(machine.commands.left(), 0);
    assert_eq!(machine.files.paths(), ["acme.plist"]);
    // Nor is a status nobody knows read as a job that is not there.
    machine.commands.answer(64, "usage");
    let unknown = machine.ran(agents.known(&name())).unwrap_err();
    assert_eq!(unknown.kind(), "refused");
}

#[test]
fn the_machine_s_own_job_is_a_daemon_of_the_system_s() {
    let machine = Machine::default();
    machine.commands.answer(NO_JOB, "");
    machine.does(2);
    let daemons = machine.installer(Manager::Launchd, "/Library/LaunchDaemons");
    let daemon = daemon().account("_acme");
    assert_eq!(machine.ran(daemons.install(&daemon)), Ok(Installed::New));
    assert_eq!(
        machine.commands.take_asked()[2],
        "launchctl bootstrap system /Library/LaunchDaemons/acme.plist"
    );
    let text = machine.text("acme.plist");
    assert!(text.contains("<string>_acme</string>"), "{text}");
}
