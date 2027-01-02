//! Claims on the disks of `.github/scripts/disks.sh`: images of the formats an
//! external drive has, mounted for the test. exFAT has neither hard links nor
//! a rename that refuses to replace on a Mac, and FAT32 has that rename alone.

#[cfg(test)]
mod disks {
    use std::future::{Future, ready};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use lunarlight_claim::{Claim, ClaimError, Fence, Held, Taken};
    use lunarlight_claim_std::StdPresence;
    use lunarlight_clock::Timer;
    use lunarlight_files::{Below, FilesErrorKind};
    use lunarlight_files_std::Directory;
    use lunarlight_rand::SystemRandom;
    use lunarlight_testkit::answered;

    /// How many take turns, and how many turns each takes.
    const TAKERS: usize = 4;
    const TURNS: usize = 10;

    /// A timer that holds its thread, as a command with no runtime waits.
    struct Sleeps;

    impl Timer for Sleeps {
        fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
            std::thread::sleep(duration);
            ready(())
        }
    }

    type OnDisk = Claim<Directory, Sleeps, StdPresence<SystemRandom>>;

    /// A directory of this test's own on the disk `variable` names.
    fn disk(variable: &str, test: &str) -> PathBuf {
        let disk = std::env::var_os(variable).expect("disks.sh mounts the disks");
        let root = PathBuf::from(disk).join(test);
        std::fs::create_dir(&root).unwrap();
        root
    }

    fn claim(root: &Path) -> OnDisk {
        Claim::new(
            Directory::new(root),
            Sleeps,
            StdPresence::new(root.join("marks"), SystemRandom),
            Below::new("claim").unwrap(),
            Duration::from_hours(1),
        )
        .unwrap()
        .looking_every(Duration::from_millis(1))
    }

    fn held(taken: Result<Taken, ClaimError>) -> Held {
        match taken {
            Ok(Taken::Held(held)) => held,
            other => panic!("the claim is not held: {other:?}"),
        }
    }

    #[test]
    #[ignore = "it needs a disk of its own: .github/scripts/disks.sh runs it"]
    fn a_claim_is_refused_on_exfat_unless_it_reserves_its_number() {
        let root = disk("LUNARLIGHT_TEST_EXFAT", "refused");
        let refused = answered(claim(&root).take("one")).unwrap().unwrap_err();
        let ClaimError::Files(error) = refused else {
            panic!("{refused:?}");
        };
        assert_eq!(error.reason(), FilesErrorKind::Unsupported, "{error}");
        let fat = disk("LUNARLIGHT_TEST_FAT32", "taken");
        assert_eq!(
            held(answered(claim(&fat).take("one")).unwrap()).fence(),
            Fence::FIRST
        );
    }

    #[test]
    #[ignore = "it needs a disk of its own: .github/scripts/disks.sh runs it"]
    fn one_at_a_time_has_a_reserved_claim_and_each_a_number_of_its_own() {
        for variable in ["LUNARLIGHT_TEST_EXFAT", "LUNARLIGHT_TEST_FAT32"] {
            let root = disk(variable, "turns");
            let count = root.join("count");
            std::fs::write(&count, "0").unwrap();
            std::thread::scope(|scope| {
                for _ in 0..TAKERS {
                    scope.spawn(|| {
                        let claim = claim(&root).reserving(true);
                        for _ in 0..TURNS {
                            let waited = claim.wait("one of several", Duration::from_mins(1));
                            let mut held = held(answered(waited).unwrap());
                            let read = std::fs::read_to_string(&count).unwrap();
                            let read: usize = read.parse().unwrap();
                            assert_eq!(answered(claim.renew(&mut held)).unwrap(), Ok(true));
                            std::fs::write(&count, (read + 1).to_string()).unwrap();
                            assert_eq!(answered(claim.release(held)).unwrap(), Ok(true));
                        }
                    });
                }
            });
            let count = std::fs::read_to_string(&count).unwrap();
            assert_eq!(count, (TAKERS * TURNS).to_string(), "{variable}");
        }
    }

    #[test]
    #[ignore = "it needs a disk of its own: .github/scripts/disks.sh runs it"]
    fn a_number_reserved_by_one_that_died_is_passed_once_a_person_says_so() {
        let root = disk("LUNARLIGHT_TEST_EXFAT", "crashed");
        std::fs::create_dir(root.join("claim")).unwrap();
        std::fs::write(root.join("claim/1"), b"").unwrap();
        for reserves in [false, true] {
            let claim = claim(&root).reserving(reserves);
            let waited = answered(claim.wait("the next", Duration::from_millis(20))).unwrap();
            assert!(matches!(waited, Ok(Taken::Unread { .. })), "{waited:?}");
        }
        let claim = claim(&root).reserving(true);
        let Ok(Taken::Unread { fence }) = answered(claim.take("the next")).unwrap() else {
            panic!("the claim is somebody's unknown");
        };
        let next = held(answered(claim.seize_unread("the next", fence)).unwrap());
        assert_eq!(next.fence().get(), 2);
        assert_eq!(answered(claim.holds(&next)).unwrap(), Ok(true));
    }
}
