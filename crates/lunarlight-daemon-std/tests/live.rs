//! A real program installed with the manager of the machine this runs on,
//! asked after and removed again.
//!
//! On Windows it runs with the other tests, for the machine, which an
//! administrator may, and for whoever runs it. Elsewhere it runs where
//! `LUNARLIGHT_DAEMON_LIVE` is set, for whoever runs it, who is signed in.

#[cfg(test)]
mod live {
    use std::future::{Future, ready};
    use std::time::Duration;

    use lunarlight_clock::Timer;
    use lunarlight_daemon::{Daemon, Installed, Name, Restart, Scope, Whose};
    use lunarlight_daemon_std::installer;
    use lunarlight_testkit::waited;

    /// A timer that holds its thread.
    #[derive(Clone, Copy)]
    struct Sleeps;

    impl Timer for Sleeps {
        fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
            std::thread::sleep(duration);
            ready(())
        }
    }

    /// A program every machine has that runs for a minute.
    fn waits(name: Name) -> Daemon {
        if cfg!(windows) {
            let root = std::env::var("SystemRoot").unwrap();
            let ping = format!(r"{root}\System32\PING.EXE");
            Daemon::new(name, ping).arguments(["-n", "60", "127.0.0.1"])
        } else {
            Daemon::new(name, "/bin/sleep").arguments(["60"])
        }
    }

    #[test]
    fn a_real_manager_keeps_a_person_s_program() {
        if cfg!(windows) || std::env::var_os("LUNARLIGHT_DAEMON_LIVE").is_some() {
            installs_asks_after_and_removes(Scope::User, "lunarlight-daemon-live-person");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_real_manager_keeps_the_machine_s_program() {
        installs_asks_after_and_removes(Scope::Machine, "lunarlight-daemon-live-machine");
    }

    #[test]
    fn a_real_manager_runs_a_person_s_program_every_minute() {
        if !cfg!(windows) && std::env::var_os("LUNARLIGHT_DAEMON_LIVE").is_none() {
            return;
        }
        let owner = Name::new("lunarlight-tests").unwrap();
        let name = Name::new("lunarlight-daemon-live-turns").unwrap();
        let ours = installer(owner, Scope::User, Sleeps).unwrap();
        waited(ours.remove(&name)).unwrap();

        let daemon = waits(name.clone()).every(Duration::from_mins(1));
        let installed = waited(ours.install(&daemon));
        // The first turn is at once.
        let ran = (0..50).any(|_| {
            std::thread::sleep(Duration::from_millis(100));
            let known = waited(ours.known(&name));
            matches!(known, Ok(known) if known.state.running == Some(true))
        });
        let again = waited(ours.install(&daemon));
        let removed = waited(ours.remove(&name));
        let gone = waited(ours.known(&name));

        assert_eq!(installed, Ok(Installed::New));
        assert!(ran, "the first turn did not come");
        assert_eq!(again, Ok(Installed::Same));
        assert_eq!(removed, Ok(true));
        assert_eq!(gone.unwrap().whose, Whose::Nobody);
    }

    /// Takes a program called `name` through all that is done with one, for
    /// whoever `scope` says.
    fn installs_asks_after_and_removes(scope: Scope, name: &str) {
        let owner = Name::new("lunarlight-tests").unwrap();
        let other = Name::new("lunarlight-others").unwrap();
        let name = Name::new(name).unwrap();
        let ours = installer(owner, scope, Sleeps).unwrap();
        let theirs = installer(other, scope, Sleeps).unwrap();
        // What a run that was cut short left.
        waited(ours.remove(&name)).unwrap();

        let daemon = waits(name.clone()).described("Lunarlight's test, 100% \"quoted\"");
        let installed = waited(ours.install(&daemon));
        // Whatever holds or does not, nothing is left on the machine.
        let known = (0..50).find_map(|_| {
            let known = waited(ours.known(&name));
            let runs = matches!(&known, Ok(known) if known.state.running == Some(true));
            std::thread::sleep(Duration::from_millis(100));
            runs.then_some(known)
        });
        let again = waited(ours.install(&daemon));
        let refused = waited(theirs.install(&daemon));
        let kept = waited(theirs.remove(&name));
        let changed = daemon.restart(Restart::Never);
        let replaced = waited(ours.install(&changed));
        let removed = waited(ours.remove(&name));
        let gone = waited(ours.known(&name));

        assert_eq!(installed, Ok(Installed::New));
        let known = known.expect("the program runs").unwrap();
        assert_eq!(known.whose, Whose::Ours);
        assert_eq!(again, Ok(Installed::Same));
        assert_eq!(refused.unwrap_err().kind(), "foreign");
        assert_eq!(kept.unwrap_err().kind(), "foreign");
        assert_eq!(replaced, Ok(Installed::Replaced));
        assert_eq!(removed, Ok(true));
        assert_eq!(gone.unwrap().whose, Whose::Nobody);
    }
}
