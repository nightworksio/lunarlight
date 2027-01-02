//! A task of Windows' scheduler.

use super::*;

#[test]
fn a_task_is_handed_over_in_no_file() {
    let machine = Machine::default();
    machine.commands.answer(NO_TASK, "ERROR");
    machine.does(2);
    let daemon = on_windows().described("caf\u{e9}");
    let installed = machine.ran(machine.tasks().install(&daemon));
    assert_eq!(installed, Ok(Installed::New));
    let person = task::For::Person(r"ACME\ann");
    let text = task::task(&daemon, &owner(), person).unwrap();
    assert_eq!(machine.commands.given(), [text.replace('\u{e9}', "&#233;")]);
    let asked = machine.commands.take_asked();
    assert_eq!(asked.len(), 3);
    assert_eq!(asked[0], r"schtasks /Query /TN \acme /XML /HRESULT");
    assert!(
        asked[1].starts_with("powershell -NoLogo -NoProfile -NonInteractive -Command \""),
        "{}",
        asked[1]
    );
    let only_where_none_is = "RegisterTask('acme', $task, 2, $null, $null, 3)";
    assert!(asked[1].contains(only_where_none_is), "{}", asked[1]);
    assert_eq!(asked[2], r"schtasks /Run /TN \acme /HRESULT");
    // The files were not asked for anything.
    let at = Below::new("acme.xml").unwrap();
    assert_eq!(
        (machine.files.creates(&at), machine.files.reads(&at)),
        (0, 0)
    );
    assert_eq!(machine.files.paths(), Vec::<String>::new());
}

#[test]
fn a_task_of_the_machine_s_signs_in_as_a_service_and_a_refusal_is_said() {
    let machine = Machine::default();
    machine.commands.answer(NO_TASK, "");
    machine.commands.answer(1, "Access is denied.");
    let tasks = machine.installer(Manager::MachineTask, TASKS);
    let refused = machine.ran(tasks.install(&on_windows())).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "`powershell` refused with 1: Access is denied."
    );
    let asked = machine.commands.take_asked();
    assert_eq!(asked.len(), 2, "one that was not taken is not run");
    assert!(asked[1].contains("$null, 5)"), "{}", asked[1]);
}

#[test]
fn a_task_that_is_there_is_started_where_it_does_not_run() {
    let machine = Machine::default();
    for (last, calls) in [(267_009, 2), (0, 3)] {
        machine.commands.answer(0, xml());
        machine.commands.answer(0, row(last));
        machine.does(calls - 2);
        let same = machine.ran(machine.tasks().install(&on_windows()));
        assert_eq!(same, Ok(Installed::Same));
        assert_eq!(machine.commands.take_asked().len(), calls, "{last}");
    }
    assert_eq!(machine.files.paths(), Vec::<String>::new());
}

#[test]
fn a_task_that_differs_is_stopped_and_replaced() {
    let machine = Machine::default();
    machine.commands.answer(0, xml());
    machine.does(1);
    machine.commands.answer(0, row(267_009));
    machine.commands.answer(0, row(1));
    machine.does(2);
    let changed = on_windows().restart(Restart::Never);
    let replaced = machine.ran(machine.tasks().install(&changed));
    assert_eq!(replaced, Ok(Installed::Replaced));
    let asked = machine.commands.take_asked();
    assert_eq!(asked[1], r"schtasks /End /TN \acme /HRESULT");
    assert_eq!(
        asked[2],
        r"schtasks /Query /TN \acme /FO CSV /V /NH /HRESULT"
    );
    let over = "RegisterTask('acme', $task, 6, $null, $null, 3)";
    assert!(asked[4].contains(over), "{}", asked[4]);
    assert_eq!(machine.timer.waits(), [Duration::from_millis(500)]);
}

#[test]
fn a_task_of_somebody_else_s_is_left() {
    let machine = Machine::default();
    let other = Name::new("other").unwrap();
    let theirs = task::task(&on_windows(), &other, task::For::Machine).unwrap();
    let place = r"\acme".to_owned();
    let foreign = DaemonError::Foreign { place };
    let tasks = machine.tasks();
    for _ in 0..2 {
        machine.commands.answer(0, theirs.clone());
    }
    assert_eq!(
        machine.ran(tasks.install(&on_windows())),
        Err(foreign.clone())
    );
    assert_eq!(machine.ran(tasks.remove(&name())), Err(foreign));
    machine.commands.answer(0, theirs);
    machine.commands.answer(0, row(0));
    let known = machine.ran(tasks.known(&name())).unwrap();
    assert_eq!(
        (known.whose, known.state.last_exit),
        (Whose::Foreign, Some(0))
    );
}

#[test]
fn a_task_is_stopped_and_taken_away() {
    let machine = Machine::default();
    let tasks = machine.installer(Manager::MachineTask, TASKS);
    machine.commands.answer(NO_TASK, "");
    assert_eq!(machine.ran(tasks.remove(&name())), Ok(false));
    machine.commands.answer(0, xml());
    machine.commands.answer(NOT_RUNNING, "");
    machine.commands.answer(0, row(1));
    machine.does(1);
    assert_eq!(machine.ran(tasks.remove(&name())), Ok(true));
    let last = machine.commands.take_asked().pop();
    assert_eq!(last.unwrap(), r"schtasks /Delete /TN \acme /F /HRESULT");

    // One that cannot be stopped, or does not stop, is not removed.
    machine.commands.answer(0, xml());
    machine.commands.answer(5, "Access is denied.");
    let refused = machine.ran(tasks.remove(&name())).unwrap_err();
    assert_eq!(refused.kind(), "refused");
    machine.commands.answer(0, xml());
    machine.does(1);
    for _ in 0..60 {
        machine.commands.answer(0, row(267_009));
    }
    let running = machine.ran(tasks.remove(&name()));
    assert_eq!(running, Err(DaemonError::Running));
    // And an answer nobody knows is no answer that there is none.
    machine.commands.answer(5, "Access is denied.");
    let unknown = machine.ran(tasks.known(&name())).unwrap_err();
    assert_eq!(unknown.kind(), "refused");
}
