//! A claim taken, kept, lost and let go of, over files, a timer and a
//! presence in memory.

#[cfg(test)]
mod claim {
    use std::future::Future;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::{Duration, SystemTime};

    use lunarlight_claim::{
        Claim, ClaimError, Error, Fence, Held, Life, Presence, PresenceError, Present, Taken,
        Unasked, Watch,
    };
    use lunarlight_files::{
        Below, Cursor, Entry, Files, FilesError, FilesErrorKind, Kept, Place, Walk, Walked,
    };
    use lunarlight_testkit::{
        Fails, FakeFiles, FakePresence, StoppedClock, StoppedTimer, answered, sendable,
    };

    const LIFETIME: Duration = Duration::from_secs(4);
    const SECOND: Duration = Duration::from_secs(1);

    /// A machine: what its processes share.
    #[derive(Default)]
    struct Machine {
        files: FakeFiles,
        timer: StoppedTimer,
        presence: FakePresence,
    }

    impl Machine {
        fn claim(&self) -> Claim<FakeFiles, StoppedTimer, FakePresence> {
            self.claim_for(LIFETIME)
        }

        fn claim_for(&self, lifetime: Duration) -> Claim<FakeFiles, StoppedTimer, FakePresence> {
            Claim::new(
                self.files.clone(),
                self.timer.clone(),
                self.presence.clone(),
                below("locks/import"),
                lifetime,
            )
            .unwrap()
        }

        /// What `work` answers, time passing as it needs.
        fn ran<F: Future>(&self, work: F) -> F::Output {
            self.timer.ran(work).unwrap()
        }

        fn text(&self, fence: u64) -> String {
            let read = answered(lunarlight_files::Files::read(&self.files, &at(fence), 1024));
            String::from_utf8(read.unwrap().unwrap().unwrap()).unwrap()
        }

        /// How long everybody slept.
        fn slept(&self) -> Duration {
            self.timer.waits().iter().sum()
        }
    }

    fn below(path: &str) -> Below {
        Below::new(path).unwrap()
    }

    /// The file of the claim taken under `fence`.
    fn at(fence: u64) -> Below {
        below(&format!("locks/import/{fence}"))
    }

    /// What a holder no host is asked after writes, heard `beat` times.
    fn written(state: &str, beat: u64, holder: &str) -> Vec<u8> {
        format!(
            "lunarlight-claim 1\nstate {state}\nbeat {beat}\nlifetime-ms 4000\npresence -\nholder {holder}\n"
        )
        .into_bytes()
    }

    fn held(taken: Result<Taken, ClaimError>) -> Held {
        match taken {
            Ok(Taken::Held(held)) => held,
            other => panic!("the claim is not held: {other:?}"),
        }
    }

    /// Who holds the claim instead.
    fn busy(taken: Result<Taken, ClaimError>) -> (u64, String) {
        match taken {
            Ok(Taken::Busy { fence, record }) => (fence.get(), record.holder().to_owned()),
            other => panic!("the claim is not busy: {other:?}"),
        }
    }

    /// Runs `then` after the read of the file of `fence` that follows
    /// `reads` others. A renewal reads it twice.
    fn after_reads(
        files: &FakeFiles,
        fence: u64,
        reads: usize,
        then: impl FnOnce(&FakeFiles) + Send + 'static,
    ) {
        for _ in 0..reads {
            files.after_read(&at(fence), |_| {});
        }
        files.after_read(&at(fence), then);
    }

    fn full() -> FilesError {
        FilesError::new(FilesErrorKind::Refused, &at(1), "No space left on device")
    }

    #[test]
    fn a_claim_is_one_holder_s_until_it_is_let_go_of() {
        let machine = Machine::default();
        let claim = machine.claim();
        assert_eq!(machine.ran(claim.standing()), Ok(None));
        let first = held(machine.ran(claim.take("one")));
        assert_eq!(
            (first.fence(), first.record().holder()),
            (Fence::FIRST, "one")
        );
        assert_eq!(
            machine.text(1),
            "lunarlight-claim 1\nstate held\nbeat 0\nlifetime-ms 4000\npresence presence-1\nholder one\n"
        );
        // Another claim of the same process is another holder.
        let other = machine.claim();
        assert_eq!(busy(machine.ran(other.take("two"))), (1, "one".to_owned()));
        assert_eq!(machine.ran(claim.holds(&first)), Ok(true));
        assert_eq!(machine.presence.known(), ["presence-1"]);

        assert_eq!(machine.ran(claim.release(first)), Ok(true));
        let (fence, record) = machine.ran(claim.standing()).unwrap().unwrap();
        let record = record.unwrap();
        assert_eq!((fence, record.is_free()), (Fence::FIRST, true));
        assert_eq!(machine.presence.known(), Vec::<String>::new());

        // The next is one higher, and what was let go of is cleared away.
        let second = held(machine.ran(other.take("two")));
        assert_eq!(second.fence().get(), 2);
        assert_eq!(machine.files.paths(), ["locks/import/2"]);
        assert_eq!(machine.timer.waits(), Vec::<Duration>::new());
    }

    #[test]
    fn a_holder_that_is_gone_without_a_word_loses_its_claim_at_once() {
        let machine = Machine::default();
        let claim = machine.claim();
        drop(held(machine.ran(claim.take("one"))));
        let second = held(machine.ran(claim.take("two")));
        assert_eq!(second.fence().get(), 2);
        assert_eq!(machine.files.paths(), ["locks/import/2"]);
        assert_eq!(machine.presence.known(), ["presence-2"]);

        // As is one whose process ended.
        machine.presence.end("presence-2");
        assert_eq!(held(machine.ran(claim.take("three"))).fence().get(), 3);
    }

    #[test]
    fn a_holder_that_lives_keeps_its_claim_however_long_it_is_silent() {
        let machine = Machine::default();
        let claim = machine.claim();
        let first = held(machine.ran(claim.take("one")));
        let bound = Duration::from_millis(40_500);
        assert_eq!(busy(machine.ran(claim.wait("two", bound))).0, 1);
        assert_eq!(machine.slept(), bound);
        assert_eq!(machine.ran(claim.holds(&first)), Ok(true));
    }

    #[test]
    fn a_holder_nobody_can_ask_after_is_gone_once_it_was_silent_for_its_lifetime() {
        let machine = Machine::default();
        machine.presence.blind(true);
        let claim = machine.claim();
        let first = held(machine.ran(claim.take("one")));
        // One look never says so, and nor does a wait that is too short.
        assert_eq!(busy(machine.ran(claim.take("two"))).0, 1);
        let short = Duration::from_millis(3_999);
        assert_eq!(busy(machine.ran(claim.wait("two", short))).0, 1);

        let before = machine.slept();
        let second = held(machine.ran(claim.wait("two", LIFETIME * 9)));
        assert_eq!(machine.slept(), before + LIFETIME);
        assert_eq!(second.fence().get(), 2);
        drop(first);
    }

    #[test]
    fn a_holder_that_is_heard_starts_its_silence_again() {
        let machine = Machine::default();
        machine
            .files
            .hold_file(&at(1), &written("held", 0, "far"), Kept::OWNER)
            .unwrap();
        for beat in 1..=3 {
            machine.files.after_read(&at(1), move |files| {
                files
                    .hold_file(&at(1), &written("held", beat, "far"), Kept::OWNER)
                    .unwrap();
            });
        }
        let claim = machine.claim();
        let taken = held(machine.ran(claim.wait("near", LIFETIME * 9)));
        assert_eq!(taken.fence().get(), 2);
        // Heard at the looks after one, two and three seconds.
        assert_eq!(machine.slept(), SECOND * 3 + LIFETIME);
    }

    #[test]
    fn a_wait_ends_as_soon_as_the_claim_is_let_go_of() {
        let machine = Machine::default();
        machine
            .files
            .hold_file(&at(1), &written("held", 0, "far"), Kept::OWNER)
            .unwrap();
        machine.files.after_read(&at(1), |files| {
            files
                .hold_file(&at(1), &written("free", 0, "far"), Kept::OWNER)
                .unwrap();
        });
        let claim = machine.claim();
        drop(held(machine.ran(claim.wait("near", LIFETIME))));
        assert_eq!(machine.timer.waits(), [SECOND]);
    }

    #[test]
    fn a_claim_another_takes_in_the_same_moment_is_the_other_s() {
        let machine = Machine::default();
        machine
            .files
            .hold_file(&at(1), &written("free", 0, "far"), Kept::OWNER)
            .unwrap();
        machine.files.after_read(&at(1), |files| {
            files
                .hold_file(&at(2), &written("held", 0, "other"), Kept::OWNER)
                .unwrap();
        });
        let claim = machine.claim();
        let lost = machine.ran(claim.take("near"));
        assert!(matches!(lost, Ok(Taken::Lost)), "{lost:?}");
        assert_eq!(machine.text(2).into_bytes(), written("held", 0, "other"));
        assert_eq!(machine.presence.known(), Vec::<String>::new());
        assert_eq!(
            busy(machine.ran(claim.take("near"))),
            (2, "other".to_owned())
        );
    }

    #[test]
    fn a_holder_that_was_only_slow_keeps_its_claim() {
        let machine = Machine::default();
        machine
            .files
            .hold_file(&at(1), &written("held", 0, "far"), Kept::OWNER)
            .unwrap();
        let claim = machine.claim();
        let mut watch = Watch::new();
        let first = claim.take_watching("near", &mut watch, Duration::ZERO);
        assert_eq!(busy(machine.ran(first)).0, 1);
        // It renews between the look that finds it silent and the file made.
        machine.files.after_read(&at(1), |files| {
            files
                .hold_file(&at(1), &written("held", 1, "far"), Kept::OWNER)
                .unwrap();
        });
        let lost = machine.ran(claim.take_watching("near", &mut watch, LIFETIME));
        assert!(matches!(lost, Ok(Taken::Lost)), "{lost:?}");
        assert_eq!(machine.files.paths(), ["locks/import/1"]);
        assert_eq!(machine.presence.known(), Vec::<String>::new());
    }

    #[test]
    fn a_holder_that_lets_go_as_it_is_taken_over_loses_nothing() {
        let machine = Machine::default();
        machine
            .files
            .hold_file(&at(1), &written("held", 0, "far"), Kept::OWNER)
            .unwrap();
        let claim = machine.claim();
        let mut watch = Watch::new();
        let first = claim.take_watching("near", &mut watch, Duration::ZERO);
        assert_eq!(busy(machine.ran(first)).0, 1);
        machine.files.after_read(&at(1), |files| {
            files
                .hold_file(&at(1), &written("free", 0, "far"), Kept::OWNER)
                .unwrap();
        });
        let taken = held(machine.ran(claim.take_watching("near", &mut watch, LIFETIME)));
        assert_eq!(taken.fence().get(), 2);
    }

    #[test]
    fn a_renewal_is_heard_and_a_lost_claim_is_not_renewed() {
        let machine = Machine::default();
        machine.presence.blind(true);
        let claim = machine.claim();
        let mut first = held(machine.ran(claim.take("one")));
        assert_eq!(machine.ran(claim.renew(&mut first)), Ok(true));
        assert_eq!(first.record().beat(), 1);
        let text = machine.text(1);
        assert!(text.contains("\nbeat 1\n"), "{text}");

        let second = held(machine.ran(claim.wait("two", LIFETIME)));
        let writes = machine.files.writes(&at(1));
        assert_eq!(machine.ran(claim.renew(&mut first)), Ok(false));
        assert_eq!(machine.ran(claim.release(first)), Ok(false));
        assert_eq!(machine.files.writes(&at(1)), writes);
        assert_eq!(machine.files.paths(), ["locks/import/2"]);
        assert_eq!(machine.ran(claim.holds(&second)), Ok(true));
    }

    #[test]
    fn a_holder_overtaken_as_it_renews_learns_so_and_lets_go() {
        let machine = Machine::default();
        let claim = machine.claim();
        let mut first = held(machine.ran(claim.take("one")));
        machine.files.after_read(&at(1), |files| {
            files
                .hold_file(&at(2), &written("held", 0, "other"), Kept::OWNER)
                .unwrap();
        });
        assert_eq!(machine.ran(claim.renew(&mut first)), Ok(false));
        assert_eq!(machine.files.paths(), ["locks/import/1", "locks/import/2"]);
        let text = machine.text(1);
        assert!(text.contains("\nstate free\n"), "{text}");
        assert_eq!(machine.ran(claim.holds(&first)), Ok(false));
    }

    #[test]
    fn numbers_go_on_where_a_holder_and_whoever_overtook_it_both_give_way() {
        let machine = Machine::default();
        let claim = machine.claim();
        let mut first = held(machine.ran(claim.take("one")));
        // The other makes its file as this one renews, finds it renewed, and
        // takes its own away while this one looks.
        machine.files.after_read(&at(1), |files| {
            files
                .hold_file(&at(2), &written("held", 0, "other"), Kept::OWNER)
                .unwrap();
        });
        machine.files.after_read(&at(1), |files| {
            assert_eq!(files.take_away(&at(2)), Ok(true));
        });
        assert_eq!(machine.ran(claim.renew(&mut first)), Ok(false));
        assert_eq!(machine.files.paths(), ["locks/import/1"]);
        let next = held(machine.ran(claim.take("two")));
        assert!(next.fence() > first.fence(), "{:?}", next.fence());
    }

    #[test]
    fn a_claim_whose_files_were_wiped_and_made_again_is_not_the_first_holder_s() {
        let machine = Machine::default();
        let claim = machine.claim();
        let first = held(machine.ran(claim.take("one")));
        assert_eq!(machine.files.take_away(&at(1)), Ok(true));
        assert_eq!(machine.ran(claim.holds(&first)), Ok(false));
        machine
            .files
            .hold_file(&at(1), &written("held", 0, "other"), Kept::OWNER)
            .unwrap();
        assert_eq!(machine.ran(claim.holds(&first)), Ok(false));
    }

    #[test]
    fn a_file_that_cannot_be_written_leaves_nothing_behind() {
        let machine = Machine::default();
        let claim = machine.claim();
        machine.files.fail_every_write(full());
        let refused = machine.ran(claim.take("one")).unwrap_err();
        assert_eq!(refused, ClaimError::Files(full()));
        assert_eq!(machine.presence.known(), Vec::<String>::new());

        // As does one that cannot be read back.
        machine.files.mend();
        machine.files.fail_reads(&at(1), Fails::Once, full());
        let unread = machine.ran(claim.take("one")).unwrap_err();
        assert_eq!(unread, ClaimError::Files(full()));
        assert_eq!(machine.files.paths(), Vec::<String>::new());
        assert_eq!(machine.presence.known(), Vec::<String>::new());
    }

    #[test]
    fn a_holder_that_cannot_write_that_it_let_go_is_gone_all_the_same() {
        let machine = Machine::default();
        let claim = machine.claim();
        let first = held(machine.ran(claim.take("one")));
        machine.files.fail_writes(&at(1), Fails::Once, full());
        let refused = machine.ran(claim.release(first)).unwrap_err();
        assert_eq!(refused, ClaimError::Files(full()));
        assert_eq!(held(machine.ran(claim.take("two"))).fence().get(), 2);
    }

    #[test]
    fn what_is_no_claim_is_left_as_it_is() {
        let machine = Machine::default();
        let claim = machine.claim();
        machine
            .files
            .hold_file(&at(7), b"notes", Kept::OWNER)
            .unwrap();
        let foreign = ClaimError::Foreign {
            path: "locks/import/7".to_owned(),
            error: Error::NotAClaim,
        };
        assert_eq!(machine.ran(claim.take("one")).unwrap_err(), foreign);
        assert_eq!(machine.files.paths(), ["locks/import/7"]);
        assert_eq!(machine.files.take_away(&at(7)), Ok(true));

        // A name that is no number is nobody's claim, and is not read.
        for name in [".1.77.0.writing", "notes", "01", "0"] {
            let path = below(&format!("locks/import/{name}"));
            machine
                .files
                .hold_file(&path, b"notes", Kept::OWNER)
                .unwrap();
        }
        assert_eq!(held(machine.ran(claim.take("one"))).fence(), Fence::FIRST);
        assert_eq!(machine.files.paths().len(), 5);
    }

    #[test]
    fn files_that_cannot_name_one_whole_refuse_the_claim_with_nobody_holding_it() {
        let machine = Machine::default();
        let claim = machine.claim();
        let refusal = || {
            let detail = "its file system has no hard links";
            FilesError::new(FilesErrorKind::Unsupported, &at(1), detail)
        };
        machine.files.fail_writes(&at(1), Fails::Once, refusal());
        let refused = machine.ran(claim.take("one")).unwrap_err();
        assert_eq!(refused, ClaimError::Files(refusal()));
        assert_eq!(machine.ran(claim.standing()), Ok(None));
        assert_eq!(machine.presence.known(), Vec::<String>::new());
    }

    impl Machine {
        /// A machine whose files name one empty before it is filled.
        fn naming_empty_first() -> Self {
            let machine = Self::default();
            machine.files.name_empty_first();
            machine
        }

        /// The same files and host, as another process has them.
        fn beside(&self) -> Self {
            Self {
                files: self.files.clone(),
                timer: StoppedTimer::default(),
                presence: self.presence.clone(),
            }
        }

        fn stands(&self, fence: u64, holds: &[u8]) {
            let held = self.files.hold_file(&at(fence), holds, Kept::OWNER);
            held.unwrap();
        }
    }

    /// The number somebody unknown has the claim under.
    fn unread(taken: Result<Taken, ClaimError>) -> u64 {
        match taken {
            Ok(Taken::Unread { fence }) => fence.get(),
            other => panic!("the claim is not somebody's unknown: {other:?}"),
        }
    }

    fn lost(taken: &Result<Taken, ClaimError>) {
        assert!(matches!(taken, Ok(Taken::Lost)), "{taken:?}");
    }

    #[test]
    fn a_number_is_reserved_by_an_empty_file_where_that_is_asked_for_alone() {
        let machine = Machine::naming_empty_first();
        let refused = machine.ran(machine.claim().take("one")).unwrap_err();
        let ClaimError::Files(error) = refused else {
            panic!("{refused:?}");
        };
        assert_eq!(error.reason(), FilesErrorKind::Unsupported);
        assert_eq!(machine.files.paths(), Vec::<String>::new());

        for machine in [machine, Machine::default()] {
            let claim = machine.claim().reserving(true);
            let mut first = held(machine.ran(claim.take("one")));
            assert_eq!(machine.ran(claim.renew(&mut first)), Ok(true));
            let other = machine.claim().reserving(true);
            assert_eq!(busy(machine.ran(other.take("two"))), (1, "one".to_owned()));
            assert_eq!(machine.ran(claim.release(first)), Ok(true));
            assert_eq!(held(machine.ran(other.take("two"))).fence().get(), 2);
        }
    }

    #[test]
    fn nobody_takes_a_claim_whose_maker_reserved_it_and_still_writes_it() {
        let machine = Machine::naming_empty_first();
        let beside = machine.beside();
        machine.files.after_name_taken(&at(1), move |_| {
            // Whether they ask for the same or not.
            for reserves in [false, true] {
                let other = beside.claim().reserving(reserves);
                assert_eq!(unread(beside.ran(other.take("two"))), 1);
                assert_eq!(unread(beside.ran(other.seize("two", Fence::FIRST))), 1);
            }
            assert_eq!(
                beside.ran(beside.claim().standing()),
                Ok(Some((Fence::FIRST, None)))
            );
        });
        let claim = machine.claim().reserving(true);
        let first = held(machine.ran(claim.take("one")));
        assert_eq!(machine.ran(claim.holds(&first)), Ok(true));
        let other = machine.claim().reserving(true);
        assert_eq!(busy(machine.ran(other.take("two"))), (1, "one".to_owned()));
    }

    #[test]
    fn a_maker_that_is_slow_gives_way_to_the_one_a_person_let_past_it() {
        let machine = Machine::naming_empty_first();
        let beside = machine.beside();
        machine.files.after_name_taken(&at(1), move |_| {
            let other = beside.claim().reserving(true);
            let next = held(beside.ran(other.seize_unread("two", Fence::FIRST)));
            assert_eq!(next.fence().get(), 2);
            // It is held for as long as its process lives.
            std::mem::forget(next);
        });
        let claim = machine.claim().reserving(true);
        lost(&machine.ran(claim.take("one")));
        assert_eq!(machine.files.paths(), ["locks/import/2"]);
        assert_eq!(busy(machine.ran(claim.take("one"))), (2, "two".to_owned()));
    }

    #[test]
    fn a_maker_that_came_to_the_end_is_not_passed_as_somebody_unknown() {
        let machine = Machine::default();
        let claim = machine.claim();
        let first = held(machine.ran(claim.take("one")));
        let other = machine.claim();
        let seized = machine.ran(other.seize_unread("two", Fence::FIRST));
        assert_eq!(busy(seized), (1, "one".to_owned()));
        assert_eq!(machine.ran(claim.holds(&first)), Ok(true));

        // It wrote after the other looked, and before the other's file stood.
        let machine = Machine::default();
        machine.stands(1, b"");
        after_reads(&machine.files, 1, 0, |files| {
            let whole = written("held", 0, "one");
            files.hold_file(&at(1), &whole, Kept::OWNER).unwrap();
        });
        lost(&machine.ran(machine.claim().seize_unread("two", Fence::FIRST)));
        assert_eq!(machine.files.paths(), ["locks/import/1"]);
    }

    #[test]
    fn what_is_left_of_a_claim_s_file_holds_it_until_a_person_says_otherwise() {
        let whole = written("held", 3, "one");
        let cuts = (0..whole.len()).map(|end| whole[..end].to_vec());
        let filled = [&whole[..9], &whole[..40], &[]].map(|left| [left, &[0; 99]].concat());
        for left in cuts.chain(filled) {
            let machine = Machine::default();
            let claim = machine.claim();
            machine.stands(1, &left);
            let shown = String::from_utf8_lossy(&left).into_owned();
            assert_eq!(unread(machine.ran(claim.take("two"))), 1, "{shown}");
            // Not by its age, however long that is.
            let waited = machine.ran(claim.wait("two", LIFETIME * 5));
            assert_eq!(unread(waited), 1, "{shown}");
            assert!(machine.slept() >= LIFETIME * 5);
            let past = machine.ran(claim.seize_unread("two", Fence::FIRST));
            assert_eq!(held(past).fence().get(), 2, "{shown}");
            assert_eq!(machine.files.paths(), ["locks/import/2"]);
        }
        // Anything else is another's file, and nobody gets past it.
        for other in [
            &b"x"[..],
            b"lunarlight-claim 2\n",
            b"\0notes",
            b"lunarlight-claim 12",
        ] {
            let machine = Machine::default();
            machine.stands(1, other);
            let claim = machine.claim();
            for refused in [
                machine.ran(claim.take("two")),
                machine.ran(claim.seize_unread("two", Fence::FIRST)),
            ] {
                let refused = refused.unwrap_err();
                assert!(matches!(refused, ClaimError::Foreign { .. }), "{refused:?}");
            }
            assert_eq!(machine.files.paths(), ["locks/import/1"]);
        }
    }

    #[test]
    fn whoever_held_the_claim_below_an_unread_file_has_lost_it_and_holds_nobody_off() {
        let machine = Machine::default();
        let claim = machine.claim();
        let mut first = held(machine.ran(claim.take("one")));
        machine.stands(2, b"");
        let other = machine.claim();
        let Ok(Taken::Unread { fence }) = machine.ran(other.take("two")) else {
            panic!("the claim is somebody's unknown");
        };
        assert_eq!(fence.get(), 2);
        // Naming the holder that was there is no way past the one unknown.
        assert_eq!(unread(machine.ran(other.seize("two", Fence::FIRST))), 2);
        let next = held(machine.ran(other.seize_unread("two", fence)));
        assert_eq!(next.fence().get(), 3);
        assert_eq!(machine.ran(claim.renew(&mut first)), Ok(false));
        assert_eq!(machine.ran(other.holds(&next)), Ok(true));
    }

    #[test]
    fn a_file_that_is_not_read_below_a_higher_number_is_nobody_s() {
        let machine = Machine::default();
        machine.stands(1, b"");
        machine.stands(2, &written("free", 0, "one"));
        let claim = machine.claim();
        let next = held(machine.ran(claim.take("two")));
        assert_eq!(next.fence().get(), 3);
        assert_eq!(machine.files.paths(), ["locks/import/3"]);
    }

    #[test]
    fn a_claim_is_seized_from_a_holder_that_lives_and_they_find_out() {
        let machine = Machine::default();
        let claim = machine.claim();
        let mut first = held(machine.ran(claim.take("one")));
        assert_eq!(busy(machine.ran(claim.take("two"))).0, 1);
        let second = held(machine.ran(claim.seize("two", first.fence())));
        assert_eq!(second.fence().get(), 2);
        assert_eq!(machine.files.paths(), ["locks/import/2"]);

        assert_eq!(machine.ran(claim.holds(&first)), Ok(false));
        assert_eq!(machine.ran(claim.renew(&mut first)), Ok(false));
        let begun = AtomicBool::new(false);
        let work = async { begun.store(true, Ordering::SeqCst) };
        assert_eq!(machine.ran(claim.during(&mut first, work)), Ok(None));
        assert!(!begun.load(Ordering::SeqCst), "the claim is another's");
        assert_eq!(machine.ran(claim.release(first)), Ok(false));
        assert_eq!(machine.ran(claim.holds(&second)), Ok(true));
        let refused = machine.ran(claim.seize("", second.fence()));
        assert_eq!(refused.unwrap_err(), ClaimError::Holder);
    }

    #[test]
    fn work_that_goes_on_is_dropped_once_its_claim_is_seized() {
        let machine = Machine::default();
        let claim = machine.claim();
        let other = machine.claim();
        let mut first = held(machine.ran(claim.take("one")));
        let work = async {
            lunarlight_clock::Timer::sleep(&machine.timer, LIFETIME / 2).await;
            drop(held(other.seize("two", Fence::FIRST).await));
            lunarlight_clock::Timer::sleep(&machine.timer, LIFETIME * 9).await;
        };
        assert_eq!(machine.ran(claim.during(&mut first, work)), Ok(None));
        // At the renewal after it was seized, a third of a lifetime later
        // at most.
        assert!(machine.files.paths().contains(&"locks/import/2".to_owned()));
        assert_eq!(first.record().beat(), 2);
    }

    #[test]
    fn a_claim_is_seized_from_the_holder_that_was_seen_and_from_no_other() {
        let machine = Machine::default();
        let claim = machine.claim();
        let first = held(machine.ran(claim.take("one")));
        let seen = first.fence();
        assert_eq!(machine.ran(claim.release(first)), Ok(true));
        let next = held(machine.ran(claim.take("another")));
        let taken = machine.ran(claim.seize("two", seen));
        assert_eq!(busy(taken), (2, "another".to_owned()));
        assert_eq!(machine.ran(claim.holds(&next)), Ok(true));

        // One below it that lives is in the way as well.
        machine
            .files
            .hold_file(&at(1), &written("held", 0, "slow"), Kept::OWNER)
            .unwrap();
        let taken = machine.ran(claim.seize("two", next.fence()));
        assert_eq!(busy(taken), (1, "slow".to_owned()));
    }

    #[test]
    fn a_holder_heard_as_its_claim_is_seized_loses_it_and_another_file_does_not() {
        for (holder, seized) in [("far", true), ("other", false)] {
            let machine = Machine::default();
            machine
                .files
                .hold_file(&at(1), &written("held", 0, "far"), Kept::OWNER)
                .unwrap();
            machine.files.after_read(&at(1), move |files| {
                files
                    .hold_file(&at(1), &written("held", 1, holder), Kept::OWNER)
                    .unwrap();
            });
            let claim = machine.claim();
            let taken = machine.ran(claim.seize("near", Fence::FIRST)).unwrap();
            assert_eq!(matches!(taken, Taken::Held(_)), seized, "{taken:?}");
            assert_eq!(matches!(taken, Taken::Lost), !seized, "{taken:?}");
        }
    }

    #[test]
    fn an_empty_file_has_its_number_from_the_moment_it_stands() {
        let machine = Machine::default();
        let claim = machine.claim();
        machine.stands(3, b"");
        let Ok(Some((three, None))) = machine.ran(claim.standing()) else {
            panic!("the file at 3 is not told");
        };
        assert_eq!(unread(machine.ran(claim.take("one"))), 3);
        // The number a person saw, and no other.
        let below = machine.ran(claim.seize_unread("one", Fence::FIRST));
        assert_eq!(unread(below), 3);
        let nameless = machine.ran(claim.seize_unread("", three)).unwrap_err();
        assert_eq!(nameless, ClaimError::Holder);
        let first = held(machine.ran(claim.seize_unread("one", three)));
        assert_eq!(first.fence().get(), 4);
        assert_eq!(machine.files.paths(), ["locks/import/4"]);

        // One that is being made above it is another's to have, or to lose.
        machine.stands(5, b"");
        assert_eq!(machine.ran(claim.holds(&first)), Ok(false));
    }

    #[test]
    fn a_claim_whose_making_was_not_flushed_is_not_held_and_a_renewal_is_heard() {
        let machine = Machine::default();
        let claim = machine.claim();
        let unflushed = || FilesError::new(FilesErrorKind::Unflushed, &at(1), "an I/O error");
        machine.files.fail_writes(&at(1), Fails::Once, unflushed());
        let refused = machine.ran(claim.take("one")).unwrap_err();
        assert_eq!(refused, ClaimError::Files(unflushed()));
        assert_eq!(machine.files.paths(), Vec::<String>::new());
        assert_eq!(machine.presence.known(), Vec::<String>::new());

        let mut first = held(machine.ran(claim.take("one")));
        machine
            .files
            .fail_writes(&at(1), Fails::Always, unflushed());
        assert_eq!(machine.ran(claim.renew(&mut first)), Ok(true));
        assert!(machine.text(1).contains("\nbeat 1\n"));
        assert_eq!(machine.ran(claim.release(first)), Ok(true));
        assert!(machine.text(1).contains("\nstate free\n"));
    }

    #[test]
    fn numbers_are_counted_and_not_sorted_as_text() {
        let machine = Machine::default();
        for fence in [9, 10] {
            machine
                .files
                .hold_file(&at(fence), &written("free", 0, "far"), Kept::OWNER)
                .unwrap();
        }
        let claim = machine.claim();
        let (fence, _) = machine.ran(claim.standing()).unwrap().unwrap();
        assert_eq!(fence.get(), 10);
        assert_eq!(held(machine.ran(claim.take("near"))).fence().get(), 11);
        assert_eq!(machine.files.paths(), ["locks/import/11"]);
    }

    #[test]
    fn the_highest_of_those_that_hold_it_is_named() {
        let machine = Machine::default();
        for (fence, holder) in [(1, "slow"), (2, "crashed")] {
            machine
                .files
                .hold_file(&at(fence), &written("held", 0, holder), Kept::OWNER)
                .unwrap();
        }
        let claim = machine.claim();
        assert_eq!(
            busy(machine.ran(claim.take("near"))),
            (2, "crashed".to_owned())
        );
        // One below it that lives is in the way as well.
        machine
            .files
            .hold_file(&at(2), &written("free", 0, "crashed"), Kept::OWNER)
            .unwrap();
        assert_eq!(
            busy(machine.ran(claim.take("near"))),
            (1, "slow".to_owned())
        );
    }

    #[test]
    fn work_goes_on_while_its_claim_is_renewed_beside_it() {
        let machine = Machine::default();
        let claim = machine.claim_for(Duration::from_secs(30));
        let mut first = held(machine.ran(claim.take("one")));
        let work = async {
            lunarlight_clock::Timer::sleep(&machine.timer, Duration::from_secs(95)).await;
            "done"
        };
        assert_eq!(
            machine.ran(claim.during(&mut first, work)),
            Ok(Some("done"))
        );
        assert_eq!(first.record().beat(), 10);
        assert_eq!(machine.ran(claim.holds(&first)), Ok(true));
    }

    #[test]
    fn work_is_dropped_where_its_claim_is_lost() {
        let machine = Machine::default();
        let claim = machine.claim();
        let mut first = held(machine.ran(claim.take("one")));
        machine
            .files
            .hold_file(&at(2), &written("free", 0, "other"), Kept::OWNER)
            .unwrap();
        // Lost before it begins, none of the work is done.
        let begun = AtomicBool::new(false);
        let work = async { begun.store(true, Ordering::SeqCst) };
        assert_eq!(machine.ran(claim.during(&mut first, work)), Ok(None));
        assert!(!begun.load(Ordering::SeqCst), "the claim is another's");
        drop(first);

        let mut second = held(machine.ran(claim.take("one")));
        assert_eq!(second.fence().get(), 3);
        after_reads(&machine.files, 3, 2, |files| {
            files
                .hold_file(&at(4), &written("held", 0, "other"), Kept::OWNER)
                .unwrap();
        });
        let long = lunarlight_clock::Timer::sleep(&machine.timer, LIFETIME * 9);
        assert_eq!(machine.ran(claim.during(&mut second, long)), Ok(None));
        assert_eq!(second.record().beat(), 2);
    }

    #[test]
    fn one_failed_renewal_is_tried_again_and_two_in_a_row_end_the_work() {
        let machine = Machine::default();
        let claim = machine.claim();
        let mut first = held(machine.ran(claim.take("one")));
        let third = LIFETIME / 3;
        let short = lunarlight_clock::Timer::sleep(&machine.timer, third * 7 / 2);
        // The second fails, and the two after it are heard.
        after_reads(&machine.files, 1, 2, |files| {
            files.fail_writes(&at(1), Fails::Once, full());
        });
        assert_eq!(machine.ran(claim.during(&mut first, short)), Ok(Some(())));
        assert_eq!(first.record().beat(), 4);

        after_reads(&machine.files, 1, 2, |files| {
            files.fail_writes(&at(1), Fails::Always, full());
        });
        let before = machine.timer.waits().len();
        let long = lunarlight_clock::Timer::sleep(&machine.timer, LIFETIME * 9);
        let refused = machine.ran(claim.during(&mut first, long)).unwrap_err();
        assert_eq!(refused, ClaimError::Files(full()));
        // The work's own wait, the lifetime the first renewal begins, and
        // before each of the two that fail a look at the timer, the pause
        // and the lifetime it would have begun.
        let look = Duration::from_millis(1);
        assert_eq!(
            machine.timer.waits()[before..],
            [
                LIFETIME * 9,
                LIFETIME,
                look,
                third,
                LIFETIME,
                look,
                third,
                LIFETIME
            ]
        );

        // One that fails before the work begins ends it at once.
        let begun = AtomicBool::new(false);
        let work = async { begun.store(true, Ordering::SeqCst) };
        let refused = machine.ran(claim.during(&mut first, work)).unwrap_err();
        assert_eq!(refused, ClaimError::Files(full()));
        assert!(!begun.load(Ordering::SeqCst), "nobody knows who holds it");
    }

    #[test]
    fn work_ends_with_the_lifetime_where_a_renewal_holds_the_thread() {
        let clock = StoppedClock::default();
        let machine = Machine {
            timer: StoppedTimer::new(&clock),
            ..Machine::default()
        };
        let claim = machine.claim();
        let mut first = held(machine.ran(claim.take("one")));
        // The disk answers the second renewal once a lifetime has passed.
        let slow = clock.clone();
        after_reads(&machine.files, 1, 2, move |_| slow.advance(LIFETIME));
        let went_on = AtomicUsize::new(0);
        let work = std::future::poll_fn(|_| {
            went_on.fetch_add(1, Ordering::SeqCst);
            std::task::Poll::<()>::Pending
        });
        let late = machine.ran(claim.during(&mut first, work));
        assert_eq!(late, Err(ClaimError::Late));
        // Once as it began, and once as the pause before the renewal ended.
        assert_eq!(went_on.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn work_ends_with_the_lifetime_that_a_slow_renewal_left_little_of() {
        let clock = StoppedClock::default();
        let machine = Machine {
            timer: StoppedTimer::new(&clock),
            ..Machine::default()
        };
        let claim = machine.claim();
        let mut first = held(machine.ran(claim.take("one")));
        // The disk answers the second renewal within the lifetime that
        // began as it was asked, and after the pause before the third.
        let slow = clock.clone();
        after_reads(&machine.files, 1, 2, move |_| {
            slow.advance(LIFETIME * 9 / 10);
        });
        let work = std::future::pending::<()>();
        let late = machine.ran(claim.during(&mut first, work));
        assert_eq!(late, Err(ClaimError::Late));
        // The look at the timer, the pause, and the lifetime.
        let passed = lunarlight_clock::Clock::now(&clock).as_millisecond();
        assert_eq!(passed, 1 + 1_333 + 4_000);
    }

    #[test]
    fn work_ends_with_the_lifetime_where_a_renewal_never_answers() {
        let clock = StoppedClock::default();
        let timer = StoppedTimer::new(&clock);
        let files = Hanging::default();
        let claim = Claim::new(&files, &timer, Unasked, below("locks/import"), LIFETIME).unwrap();
        let mut first = held(timer.ran(claim.take("one")).unwrap());
        let work = async {
            files.hangs.store(true, Ordering::SeqCst);
            std::future::pending::<()>().await;
        };
        let late = timer.ran(claim.during(&mut first, work)).unwrap();
        assert_eq!(late, Err(ClaimError::Late));
        let passed = lunarlight_clock::Clock::now(&clock).as_millisecond();
        assert_eq!(passed, 4_000);
        // As does one whose first renewal does not answer.
        let late = timer.ran(claim.during(&mut first, async {})).unwrap();
        assert_eq!(late, Err(ClaimError::Late));
    }

    /// A timer that holds the thread, so each wait is over as it is had.
    struct Holds;

    impl lunarlight_clock::Timer for Holds {
        fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
            std::future::ready(())
        }
    }

    #[test]
    fn a_timer_that_holds_the_thread_counts_no_lifetime_and_no_work_begins() {
        let files = FakeFiles::new();
        let claim = Claim::new(&files, Holds, Unasked, below("locks/import"), LIFETIME).unwrap();
        let mut first = held(answered(claim.take("one")).unwrap());
        let late = answered(claim.during(&mut first, async {})).unwrap();
        assert_eq!(late, Err(ClaimError::Late));
    }

    /// Files whose writes never answer once they are told to hang.
    #[derive(Default)]
    struct Hanging {
        files: FakeFiles,
        hangs: AtomicBool,
    }

    impl Files for Hanging {
        async fn read(&self, path: &Below, most: u64) -> Result<Option<Vec<u8>>, FilesError> {
            self.files.read(path, most).await
        }

        async fn write(&self, path: &Below, text: Vec<u8>, kept: Kept) -> Result<(), FilesError> {
            if self.hangs.load(Ordering::SeqCst) {
                std::future::pending::<()>().await;
            }
            self.files.write(path, text, kept).await
        }

        async fn remove(&self, path: &Below) -> Result<bool, FilesError> {
            self.files.remove(path).await
        }

        async fn create(&self, at: &Below, text: Vec<u8>, kept: Kept) -> Result<bool, FilesError> {
            self.files.create(at, text, kept).await
        }

        async fn rename(&self, from: &Below, to: &Below, kept: Kept) -> Result<bool, FilesError> {
            self.files.rename(from, to, kept).await
        }

        async fn exists(&self, path: &Below) -> Result<bool, FilesError> {
            self.files.exists(path).await
        }

        async fn make_directory(&self, path: &Below, kept: Kept) -> Result<bool, FilesError> {
            self.files.make_directory(path, kept).await
        }

        async fn list(&self, at: Place<'_>, most: usize) -> Result<Option<Vec<Entry>>, FilesError> {
            self.files.list(at, most).await
        }

        async fn walk(
            &self,
            at: Place<'_>,
            walk: Walk<'_>,
            after: &Cursor,
        ) -> Result<Option<Walked>, FilesError> {
            self.files.walk(at, walk, after).await
        }

        async fn modified(&self, path: &Below) -> Result<Option<SystemTime>, FilesError> {
            self.files.modified(path).await
        }
    }

    #[test]
    fn a_name_no_claim_holds_is_refused_before_anything_is_asked() {
        let machine = Machine::default();
        let claim = machine.claim();
        for holder in ["", "two\nlines"] {
            let refused = machine.ran(claim.take(holder)).unwrap_err();
            assert_eq!(refused, ClaimError::Holder);
        }
        let directory = below("locks/import");
        assert_eq!(machine.files.looks(Place::Below(&directory)), 0);
    }

    #[test]
    fn a_host_that_makes_no_presence_makes_no_claim() {
        let machine = Machine::default();
        let error = PresenceError::new("read-only");
        machine.presence.fail_next(error.clone());
        let refused = machine.ran(machine.claim().take("one")).unwrap_err();
        assert_eq!(refused, ClaimError::Presence(error));
        assert_eq!(machine.files.paths(), Vec::<String>::new());
    }

    /// A host whose presences have a name no claim holds.
    struct Odd;

    impl Presence for Odd {
        fn enter(&self) -> impl Future<Output = Result<Present, PresenceError>> + Send {
            std::future::ready(Ok(Present::new("two\nlines".to_owned(), ())))
        }

        fn ask(&self, _: &str) -> impl Future<Output = Life> + Send {
            std::future::ready(Life::Lives)
        }

        fn forget(&self, _: &str) -> impl Future<Output = ()> + Send {
            std::future::ready(())
        }
    }

    #[test]
    fn a_holder_with_no_name_to_ask_by_is_judged_by_its_silence() {
        let machine = Machine::default();
        let (files, timer) = (&machine.files, &machine.timer);
        let directory = below("locks/import");
        let odd = Claim::new(files, timer, Odd, directory.clone(), LIFETIME).unwrap();
        let first = held(machine.ran(odd.take("odd")));
        assert_eq!(first.record().presence(), None);
        let unasked = Claim::new(files, timer, Unasked, directory, LIFETIME).unwrap();
        let second = held(machine.ran(unasked.wait("unasked", LIFETIME)));
        assert_eq!(
            (second.fence().get(), second.record().presence()),
            (2, None)
        );
    }

    #[test]
    fn a_host_that_cannot_ask_judges_a_named_holder_by_its_silence() {
        let machine = Machine::default();
        let first = held(machine.ran(machine.claim().take("one")));
        assert_eq!(first.record().presence(), Some("presence-1"));
        let (files, timer) = (&machine.files, &machine.timer);
        let directory = below("locks/import");
        let unasked = Claim::new(files, timer, Unasked, directory, LIFETIME).unwrap();
        assert_eq!(busy(machine.ran(unasked.take("two"))).0, 1);
        let second = held(machine.ran(unasked.wait("two", LIFETIME)));
        assert_eq!(second.fence().get(), 2);
        // It has no presence of its own to take away as it lets go, and
        // cannot take away the one before it.
        assert_eq!(machine.ran(unasked.release(second)), Ok(true));
        assert_eq!(machine.presence.known(), ["presence-1"]);
    }

    #[test]
    fn a_lifetime_is_a_millisecond_at_least_and_one_a_claim_can_write() {
        let made = |lifetime| {
            let files = FakeFiles::new();
            let timer = StoppedTimer::default();
            Claim::new(files, timer, Unasked, below("locks"), lifetime).map(|_| ())
        };
        assert_eq!(made(Duration::from_millis(1)), Ok(()));
        for lifetime in [Duration::ZERO, Duration::from_micros(999), Duration::MAX] {
            assert_eq!(made(lifetime), Err(ClaimError::Lifetime));
        }
    }

    #[test]
    fn a_wait_looks_as_often_as_the_lifetime_asks_or_the_caller_says() {
        let looked = |lifetime, every: Option<Duration>| {
            let machine = Machine::default();
            machine
                .files
                .hold_file(&at(1), &written("held", 0, "far"), Kept::OWNER)
                .unwrap();
            let claim = machine.claim_for(lifetime);
            let claim = match every {
                Some(every) => claim.looking_every(every),
                None => claim,
            };
            busy(machine.ran(claim.wait("near", Duration::from_secs(2))));
            machine.timer.waits()[0]
        };
        let ms = Duration::from_millis;
        assert_eq!(looked(ms(2_000), None), ms(500));
        assert_eq!(looked(ms(60_000), None), SECOND);
        assert_eq!(looked(ms(1), None), ms(1));
        assert_eq!(looked(ms(2_000), Some(ms(700))), ms(700));
        assert_eq!(looked(ms(2_000), Some(Duration::ZERO)), ms(1));
    }

    #[test]
    fn the_files_are_made_as_the_caller_says() {
        // A claim takes its name in one step beside, and its release needs none.
        let machine = Machine::default();
        drop(held(machine.ran(machine.claim().take("one"))));
        assert_eq!(
            machine.files.kept(&at(1)),
            Some(Kept::OWNER.named_whole(true))
        );
        let shared = machine.claim().kept(Kept::SHARED);
        let second = held(machine.ran(shared.take("two")));
        assert_eq!(
            machine.files.kept(&at(2)),
            Some(Kept::SHARED.named_whole(true))
        );
        assert_eq!(machine.ran(shared.release(second)), Ok(true));
        assert_eq!(machine.files.kept(&at(2)), Some(Kept::SHARED));
    }

    #[test]
    fn neither_the_directory_nor_a_port_is_shown_and_every_wait_may_move_thread() {
        let machine = Machine::default();
        let claim = machine.claim();
        assert_eq!(format!("{claim:?}"), "Claim { lifetime: 4s, .. }");
        let mut first = held(machine.ran(sendable(claim.wait("one", LIFETIME))));
        let kept = machine.ran(sendable(claim.during(&mut first, async {})));
        assert_eq!(kept, Ok(Some(())));
        assert_eq!(machine.ran(sendable(claim.release(first))), Ok(true));
    }
}
