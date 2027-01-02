//! Claims between real processes: each test runs its own binary again as the
//! processes that contend, over a directory of the host.

#[cfg(test)]
mod processes {
    use std::future::{Future, ready};
    use std::io::{BufRead as _, BufReader, Write as _};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::time::Duration;

    use lunarlight_claim::{Claim, ClaimError, Held, Taken};
    use lunarlight_claim_std::StdPresence;
    use lunarlight_clock::Timer;
    use lunarlight_files::Below;
    use lunarlight_files_std::Directory;
    use lunarlight_rand::SystemRandom;
    use lunarlight_testkit::{Scratch, answered};

    /// The variable that tells a process of these tests where it contends.
    const WHERE: &str = "LUNARLIGHT_CLAIM_TEST";

    /// What a process says once it holds the claim.
    const HOLDS: &str = "it holds the claim";

    /// How many processes take turns, and how many turns each takes.
    const PROCESSES: usize = 4;
    const TURNS: usize = 25;

    /// The claim the processes contend for.
    type Contended = Claim<Directory, Sleeps, StdPresence<SystemRandom>>;

    /// A timer that holds its thread, as a command with no runtime waits.
    struct Sleeps;

    impl Timer for Sleeps {
        fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
            std::thread::sleep(duration);
            ready(())
        }
    }

    /// The claim below `root`, whose holder is judged by its process alone:
    /// its lifetime outlasts the test.
    fn claim(root: &Path) -> Contended {
        Claim::new(
            Directory::new(root),
            Sleeps,
            StdPresence::new(root.join("marks"), SystemRandom),
            Below::new("claims/count").unwrap(),
            Duration::from_hours(1),
        )
        .unwrap()
        .looking_every(Duration::from_millis(1))
    }

    /// The claim, once it is had. On Windows a file another process has open
    /// may be refused for a moment, which is asked again.
    fn taken(claim: &Contended, who: &str) -> Held {
        for _ in 0..1_000 {
            match answered(claim.wait(who, Duration::from_mins(1))).unwrap() {
                Ok(Taken::Held(held)) => return held,
                Err(ClaimError::Files(_)) if cfg!(windows) => {}
                other => panic!("{who} did not get its turn: {other:?}"),
            }
        }
        panic!("{who} was refused too often");
    }

    /// This binary run again, for `test` alone, contending below `root`.
    fn process(test: &str, root: &Path) -> Child {
        Command::new(std::env::current_exe().unwrap())
            .args([&format!("processes::{test}"), "--exact", "--nocapture"])
            .env(WHERE, root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap()
    }

    fn contends() -> Option<PathBuf> {
        std::env::var_os(WHERE).map(PathBuf::from)
    }

    /// Each process reads a number and writes it back one higher, which
    /// loses a turn as soon as two of them do it at once.
    #[test]
    fn processes_take_turns_and_no_two_at_once() {
        if let Some(root) = contends() {
            let claim = claim(&root);
            let count = root.join("count");
            for _ in 0..TURNS {
                let held = taken(&claim, "one of several");
                let read: usize = std::fs::read_to_string(&count).unwrap().parse().unwrap();
                std::thread::yield_now();
                std::fs::write(&count, (read + 1).to_string()).unwrap();
                let released = answered(claim.release(held)).unwrap();
                assert!(cfg!(windows) || released == Ok(true), "{released:?}");
            }
            return;
        }
        let made = Scratch::new("lunarlight-claim-std-turns").unwrap();
        made.write("count", "0").unwrap();
        let running: Vec<Child> = (0..PROCESSES)
            .map(|_| process("processes_take_turns_and_no_two_at_once", made.path()))
            .collect();
        for process in running {
            let ended = process.wait_with_output().unwrap();
            let said = String::from_utf8_lossy(&ended.stdout);
            assert!(ended.status.success(), "{said}");
        }
        let count = std::fs::read_to_string(made.path().join("count")).unwrap();
        assert_eq!(count, (PROCESSES * TURNS).to_string());

        // Each turn had a number of its own, and the last is the highest.
        let standing = answered(claim(made.path()).standing()).unwrap();
        let (fence, _) = standing.unwrap().unwrap();
        assert!(
            fence.get() >= u64::try_from(PROCESSES * TURNS).unwrap(),
            "{fence}"
        );
    }

    #[test]
    fn the_claim_of_a_process_that_is_killed_is_taken_over_and_no_sooner() {
        if let Some(root) = contends() {
            let _held = taken(&claim(&root), "the one that is killed");
            writeln!(std::io::stdout(), "{HOLDS}").unwrap();
            // Until it is killed, or whoever ran it is gone.
            std::io::stdin().read_line(&mut String::new()).unwrap();
            return;
        }
        let made = Scratch::new("lunarlight-claim-std-killed").unwrap();
        let mut killed = process(
            "the_claim_of_a_process_that_is_killed_is_taken_over_and_no_sooner",
            made.path(),
        );
        let said = BufReader::new(killed.stdout.take().unwrap()).lines();
        let holds = said.map_while(Result::ok).any(|line| line.ends_with(HOLDS));
        assert!(holds, "the process ended before it had the claim");

        let claim = claim(made.path());
        let busy = answered(claim.wait("the next", Duration::from_millis(20))).unwrap();
        assert!(matches!(busy, Ok(Taken::Busy { .. })), "{busy:?}");
        killed.kill().unwrap();
        killed.wait().unwrap();
        assert_eq!(taken(&claim, "the next").fence().get(), 2);
    }

    #[test]
    fn a_process_whose_claim_is_seized_while_it_lives_finds_out() {
        if let Some(root) = contends() {
            let claim = claim(&root);
            let mut held = taken(&claim, "the one it is seized from");
            writeln!(std::io::stdout(), "{HOLDS}").unwrap();
            std::io::stdin().read_line(&mut String::new()).unwrap();
            assert_eq!(answered(claim.renew(&mut held)).unwrap(), Ok(false));
            assert_eq!(answered(claim.release(held)).unwrap(), Ok(false));
            return;
        }
        let made = Scratch::new("lunarlight-claim-std-seized").unwrap();
        let mut living = process(
            "a_process_whose_claim_is_seized_while_it_lives_finds_out",
            made.path(),
        );
        let mut said = BufReader::new(living.stdout.take().unwrap()).lines();
        let holds = said
            .by_ref()
            .map_while(Result::ok)
            .any(|line| line.ends_with(HOLDS));
        assert!(holds, "the process ended before it had the claim");

        let claim = claim(made.path());
        let Ok(Taken::Busy { fence, .. }) = answered(claim.take("the next")).unwrap() else {
            panic!("the process that lives has the claim");
        };
        let seized = answered(claim.seize("the next", fence)).unwrap();
        let Ok(Taken::Held(next)) = seized else {
            panic!("the claim is not seized: {seized:?}");
        };
        writeln!(living.stdin.take().unwrap(), "go on").unwrap();
        // It writes to the end of its output before it ends.
        let rest: Vec<String> = said.map_while(Result::ok).collect();
        assert!(living.wait().unwrap().success(), "{rest:?}");
        assert_eq!(answered(claim.holds(&next)).unwrap(), Ok(true));
    }

    /// What stands in the claim's directory after a crash, each made of
    /// `record`, what the file of a holder that died says.
    fn crashed(directory: &Path, step: usize, record: &[u8]) -> u64 {
        std::fs::remove_dir_all(directory).unwrap();
        std::fs::create_dir(directory).unwrap();
        // As a claim makes it, whatever the umask: where others may put a name,
        // a file with two of them is refused.
        #[cfg(unix)]
        {
            let own = std::os::unix::fs::PermissionsExt::from_mode(0o700);
            std::fs::set_permissions(directory, own).unwrap();
        }
        let hidden = directory.join(".1._.7.0.writing");
        let named = directory.join("1");
        match step {
            // It has both its names: the link was made, and the hidden one
            // was not taken away.
            0 => {
                std::fs::write(&hidden, record).unwrap();
                std::fs::hard_link(&hidden, &named).unwrap();
                2
            }
            // Written in part, and whole, and not named yet.
            1 => {
                std::fs::write(&hidden, &record[..9]).unwrap();
                1
            }
            2 => {
                std::fs::write(&hidden, record).unwrap();
                1
            }
            // Empty at its name: it was reserved, and its maker died.
            _ => {
                std::fs::write(&named, b"").unwrap();
                2
            }
        }
    }

    #[test]
    fn a_crash_at_any_step_lets_no_two_in_and_one_step_alone_waits_for_a_person() {
        let test = "a_crash_at_any_step_lets_no_two_in_and_one_step_alone_waits_for_a_person";
        if let Some(root) = contends() {
            let _held = taken(&claim(&root), "the one that dies");
            writeln!(std::io::stdout(), "{HOLDS}").unwrap();
            std::io::stdin().read_line(&mut String::new()).unwrap();
            return;
        }
        let made = Scratch::new("lunarlight-claim-std-crashed").unwrap();
        let mut dies = process(test, made.path());
        let said = BufReader::new(dies.stdout.take().unwrap()).lines();
        let holds = said.map_while(Result::ok).any(|line| line.ends_with(HOLDS));
        assert!(holds, "the process ended before it had the claim");
        dies.kill().unwrap();
        dies.wait().unwrap();
        let directory = made.path().join("claims/count");
        let record = std::fs::read(directory.join("1")).unwrap();

        // The one step whose file names the holder is first: whoever takes the
        // claim from it forgets its mark.
        for step in 0..4 {
            let number = crashed(&directory, step, &record);
            let (one, other) = (claim(made.path()), claim(made.path()));
            let mut first = answered(one.take("the next")).unwrap();
            if step == 3 {
                // Nobody gets past that one by themselves: a person says so.
                let Ok(Taken::Unread { fence }) = first else {
                    panic!("somebody unknown has it: {first:?}");
                };
                first = answered(one.seize_unread("the next", fence)).unwrap();
            }
            let Ok(Taken::Held(first)) = first else {
                panic!("step {step} locks the next one out: {first:?}");
            };
            assert_eq!(first.fence().get(), number, "{step}");
            let second = answered(other.take("another")).unwrap();
            assert!(
                matches!(second, Ok(Taken::Busy { .. })),
                "{step}: {second:?}"
            );
            assert_eq!(answered(one.holds(&first)).unwrap(), Ok(true), "{step}");
        }
    }
}
