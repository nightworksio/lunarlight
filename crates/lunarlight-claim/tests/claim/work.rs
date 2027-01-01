//! Work that goes on while its claim is renewed beside it, and how it ends.

use super::*;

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
