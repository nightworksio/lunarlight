use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::SeqCst;

use lunarlight_port::poll_once;

use super::*;
use crate::notice::NoticesError;
use crate::testing::run;

/// What each notice of the tests is sent to, which nothing may tell.
const ADA: &str = "ada@example.test";

/// What a test that lost nothing was told.
const NONE: [(usize, &str); 0] = [];

/// The `n`th notice of a test, told from the others by its address.
fn taken(n: usize) -> Notice {
    Notice::Taken {
        to: format!("{n}-{ADA}").into(),
    }
}

/// A sender that keeps whom it was handed a notice for, and answers once it
/// is open.
struct Gate {
    handed: Mutex<Vec<String>>,
    open: AtomicBool,
    fails: bool,
}

impl Notices for Gate {
    async fn send(&self, notice: Notice) -> Result<(), NoticesError> {
        let named = notice.address().to_owned();
        self.handed.lock().unwrap().push(named);
        if !self.open.load(SeqCst) {
            std::future::pending::<()>().await;
        }
        if self.fails {
            Err(NoticesError)
        } else {
            Ok(())
        }
    }
}

/// An outbox of a test, what is behind it, and what it told of.
struct Tested {
    outbox: Outbox,
    gate: Arc<Gate>,
    told: Arc<Mutex<Vec<Lost>>>,
}

impl Tested {
    /// An outbox that holds `most`, over a gate that is `open` and `fails`.
    fn new(most: usize, open: bool, fails: bool) -> Self {
        let gate = Arc::new(Gate {
            handed: Mutex::default(),
            open: AtomicBool::new(open),
            fails,
        });
        let told: Arc<Mutex<Vec<Lost>>> = Arc::default();
        let keep = Arc::clone(&told);
        let most = NonZeroUsize::new(most).unwrap();
        let outbox = Outbox::bounded(most, Arc::clone(&gate), move |lost| {
            keep.lock().unwrap().push(lost);
        });
        Self { outbox, gate, told }
    }

    /// The same, with `count` notices put in it.
    fn holding(self, count: usize) -> Self {
        for n in 0..count {
            self.outbox.put(taken(n));
        }
        self
    }

    fn handed(&self) -> usize {
        self.gate.handed.lock().unwrap().len()
    }

    fn told(&self) -> Vec<(usize, &'static str)> {
        let told = self.told.lock().unwrap();
        told.iter()
            .map(|lost| (lost.count(), lost.why().name()))
            .collect()
    }
}

/// Whether `work` is done once it was asked again.
fn asked(work: &mut Boxed<'static, ()>) -> bool {
    poll_once(work.as_mut()).is_ready()
}

#[test]
fn a_notice_waits_until_work_is_asked_for_and_is_sent_in_its_order() {
    let tested = Tested::new(9, true, false);
    assert!(tested.outbox.begin().is_none());
    assert!(tested.outbox.finish().is_none());
    // Its clones are the one outbox.
    let clone = tested.outbox.clone();
    clone.put(taken(0));
    clone.put(taken(1));
    assert_eq!(tested.handed(), 0);
    run(tested.outbox.begin().unwrap());
    let named = [taken(0), taken(1)].map(|notice| notice.address().to_owned());
    assert_eq!(*tested.gate.handed.lock().unwrap(), named);
    assert!(clone.finish().is_none());
    clone.put(taken(2));
    run(clone.finish().unwrap());
    assert_eq!(tested.handed(), 3);
    assert_eq!(tested.told(), NONE);
}

#[test]
fn an_outbox_that_is_full_lets_go_of_a_notice_and_tells_it_once_work_is_asked_for() {
    let tested = Tested::new(2, true, false).holding(4);
    // Nothing of the program's is called while whoever asked waits.
    assert_eq!(tested.told(), NONE);
    run(tested.outbox.finish().unwrap());
    assert_eq!(tested.handed(), 2);
    assert_eq!(tested.told(), [(2, "full")]);
    // It is told once, and there is a place again.
    let tested = tested.holding(1);
    run(tested.outbox.begin().unwrap());
    assert_eq!((tested.handed(), tested.told().len()), (3, 1));
}

#[test]
fn a_sender_that_fails_is_told_of_with_nothing_of_the_notice() {
    let tested = Tested::new(9, true, true).holding(2);
    run(tested.outbox.finish().unwrap());
    assert_eq!(tested.told(), [(1, "unsent"), (1, "unsent")]);
    let lost = tested.told.lock().unwrap()[0];
    assert_eq!(lost.kind(), "taken");
    assert_eq!(
        lost.to_string(),
        "notices of the kind `taken` not sent: 1, as the sender failed"
    );
    assert!(!format!("{lost:?}").contains(ADA));
}

#[test]
fn eight_are_on_their_way_at_once_and_the_rest_wait() {
    let tested = Tested::new(20, false, false).holding(5);
    let mut first = tested.outbox.begin().unwrap();
    assert!(!asked(&mut first));
    assert_eq!(tested.handed(), 5);
    // Work of a program that goes on fills what is free.
    let tested = tested.holding(6);
    let mut second = tested.outbox.begin().unwrap();
    assert!(!asked(&mut second));
    assert_eq!(tested.handed(), 8);
    assert!(tested.outbox.begin().is_none());
    // Work of one that may stop waits for no other.
    let mut last = tested.outbox.finish().unwrap();
    assert!(!asked(&mut last));
    assert_eq!(tested.handed(), 11);
    assert_eq!(tested.told(), NONE);
}

#[test]
fn a_notice_that_is_put_while_others_are_sent_is_taken_up_by_the_same_work() {
    struct Again {
        outbox: Mutex<Option<Outbox>>,
        handed: Mutex<Vec<Notice>>,
    }
    impl Notices for Again {
        fn send(&self, notice: Notice) -> impl Future<Output = Result<(), NoticesError>> + Send {
            self.handed.lock().unwrap().push(notice);
            if let Some(outbox) = self.outbox.lock().unwrap().take() {
                outbox.put(taken(1));
            }
            std::future::ready(Ok(()))
        }
    }
    let again = Arc::new(Again {
        outbox: Mutex::default(),
        handed: Mutex::default(),
    });
    let outbox = Outbox::new(Arc::clone(&again), |_| {});
    *again.outbox.lock().unwrap() = Some(outbox.clone());
    outbox.put(taken(0));
    run(outbox.begin().unwrap());
    assert_eq!(*again.handed.lock().unwrap(), [taken(0), taken(1)]);
}

#[test]
fn work_that_is_cut_tells_what_was_on_its_way_and_leaves_the_rest() {
    let tested = Tested::new(20, false, false).holding(10);
    let mut cut = tested.outbox.begin().unwrap();
    assert!(!asked(&mut cut));
    drop(cut);
    assert_eq!(tested.told(), [(1, "cut"); 8]);
    tested.gate.open.store(true, SeqCst);
    // Work never asked loses nothing, and holds nothing up.
    drop(tested.outbox.begin().unwrap());
    run(tested.outbox.begin().unwrap());
    assert_eq!((tested.handed(), tested.told().len()), (10, 8));
}

#[test]
fn an_outbox_let_go_of_tells_what_it_held() {
    let tested = Tested::new(2, true, false).holding(3);
    let Tested { outbox, told, .. } = tested;
    let clone = outbox.clone();
    drop(outbox);
    assert_eq!(told.lock().unwrap().len(), 0);
    drop(clone);
    let told: Vec<String> = told.lock().unwrap().iter().map(Lost::to_string).collect();
    assert_eq!(
        told,
        [
            "notices of the kind `taken` not sent: 1, as no more may wait",
            "notices of the kind `taken` not sent: 1, as the work was cut before the sender answered",
            "notices of the kind `taken` not sent: 1, as the work was cut before the sender answered",
        ]
    );
}

#[test]
fn an_outbox_shows_how_many_wait_and_nothing_of_them() {
    let outbox = Outbox::new(
        Gate {
            handed: Mutex::default(),
            open: AtomicBool::new(true),
            fails: false,
        },
        |_| {},
    );
    outbox.put(taken(0));
    assert_eq!(
        format!("{outbox:?}"),
        "Outbox { waiting: 1, most: 256, .. }"
    );
}
