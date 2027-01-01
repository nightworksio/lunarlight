use std::sync::Mutex;

use lunarlight_clock::{Clock as _, SystemClock};
use lunarlight_testkit::Scratch;
use lunarlight_testkit::conformance::{files_conformance, opened_conformance, staged_conformance};

use super::*;

#[tokio::test(flavor = "current_thread")]
async fn a_directory_on_blocking_threads_passes_again_and_again() {
    let made = Scratch::new("lunarlight-moth-tokio-files").unwrap();
    let files = TokioFiles::new(Directory::new(made.path()));
    assert_eq!(files.directory().root(), made.path());
    for _ in 0..2 {
        assert_eq!(files_conformance().run(&files).await, Ok(()));
        assert_eq!(staged_conformance().run(&files).await, Ok(()));
        assert_eq!(opened_conformance().run(&files).await, Ok(()));
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_call_whose_thread_panicked_is_refused_naming_the_path() {
    let path = Below::new("state/kept.json").unwrap();
    let panicked = blocking(path, |_| -> Result<(), FilesError> {
        panic!("the disk is gone")
    });
    let refused = panicked.await.unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Refused);
    assert_eq!(refused.path(), "state/kept.json");
}

#[cfg(unix)]
#[tokio::test(flavor = "current_thread")]
async fn the_rest_of_the_port_is_done_as_the_directory_does_it() {
    let made = Scratch::new("lunarlight-moth-tokio-files-rest").unwrap();
    let files = TokioFiles::new(Directory::new(made.path()));
    let below = |path: &str| Below::new(path).unwrap();
    let names = |listed: Vec<Entry>| -> Vec<String> {
        listed.iter().map(|entry| entry.name().to_owned()).collect()
    };
    let (at, moved) = (below("state/kept.json"), below("moved/kept.json"));

    let create = |contents: &[u8]| files.create(&at, contents.to_vec(), Kept::OWNER);
    assert_eq!(create(b"kept").await, Ok(true));
    assert_eq!(create(b"again").await, Ok(false));
    assert_eq!(files.exists(&at).await, Ok(true));
    assert_eq!(files.exists(&moved).await, Ok(false));
    assert!(files.modified(&at).await.unwrap().is_some());
    assert_eq!(files.modified(&moved).await, Ok(None));

    assert_eq!(files.rename(&at, &moved, Kept::OWNER).await, Ok(true));
    assert_eq!(files.read(&moved, 8).await, Ok(Some(b"kept".to_vec())));
    assert_eq!(create(b"new").await, Ok(true));
    assert_eq!(files.rename(&at, &moved, Kept::OWNER).await, Ok(false));

    let deeper = below("moved/deeper");
    assert_eq!(files.make_directory(&deeper, Kept::OWNER).await, Ok(true));
    assert_eq!(files.make_directory(&deeper, Kept::OWNER).await, Ok(false));
    let inside = files.list(Place::Below(&below("moved")), 2).await;
    assert_eq!(names(inside.unwrap().unwrap()), ["deeper", "kept.json"]);
    let held = files.remove_directory(&below("moved")).await.unwrap_err();
    assert_eq!(held.reason(), FilesErrorKind::Refused);
    let emptied = below("moved/emptied");
    assert_eq!(files.make_directory(&emptied, Kept::OWNER).await, Ok(true));
    assert_eq!(files.remove_directory(&emptied).await, Ok(true));
    assert_eq!(files.remove_directory(&emptied).await, Ok(false));
    let root = files.list(Place::Root, 8).await;
    assert_eq!(names(root.unwrap().unwrap()), ["moved", "state"]);
    let over = files.list(Place::Root, 1).await.unwrap_err();
    assert_eq!(over.reason(), FilesErrorKind::TooLarge);

    // A walk is the directory's, a page at a time after its cursor.
    let paths = |page: &Walked| -> Vec<String> {
        let found = page.found().iter();
        found
            .map(|found| found.path().as_str().to_owned())
            .collect()
    };
    let walk = Walk::deep().by(1);
    let first = files.walk(Place::Root, walk, &Cursor::start()).await;
    let first = first.unwrap().unwrap();
    assert_eq!(paths(&first), ["moved/kept.json"]);
    let rest = files.walk(Place::Root, walk, first.next().unwrap()).await;
    assert_eq!(paths(&rest.unwrap().unwrap()), ["state/kept.json"]);
    // The names it passes over go to the thread that walks.
    let passing = walk.passing_over(&["moved"]);
    let others = files.walk(Place::Root, passing, &Cursor::start()).await;
    assert_eq!(paths(&others.unwrap().unwrap()), ["state/kept.json"]);
    // It asks its caller about each directory where the caller has a rule,
    // which may hold what the caller borrows.
    let (left_out, asked) = ("moved".to_owned(), Mutex::new(Vec::new()));
    let passes = |name: &str| {
        asked.lock().unwrap().push(name.to_owned());
        name == left_out
    };
    let ruled = Walk::deep().passing_over_by(PassingRule::new("left out", &passes));
    let kept = files.walk(Place::Root, ruled, &Cursor::start()).await;
    assert_eq!(paths(&kept.unwrap().unwrap()), ["state/kept.json"]);
    let mut asked = asked.into_inner().unwrap();
    asked.sort_unstable();
    asked.dedup();
    assert_eq!(asked, ["moved", "state"]);
    let moved = below("moved");
    let inside = files
        .walk(Place::Below(&moved), Walk::shallow(), &Cursor::start())
        .await;
    assert_eq!(paths(&inside.unwrap().unwrap()), ["moved/kept.json"]);
    let bad = files.walk(Place::Root, walk, &Cursor::new("next")).await;
    assert_eq!(bad.unwrap_err().reason(), FilesErrorKind::BadCursor);
}

#[tokio::test(flavor = "current_thread")]
async fn a_listing_whose_thread_panicked_is_refused_naming_its_place() {
    let listing = |place: Option<Below>| {
        blocking_at(place, |_| -> Result<(), FilesError> {
            panic!("the disk is gone")
        })
    };
    let root = listing(None).await.unwrap_err();
    assert_eq!((root.reason(), root.path()), (FilesErrorKind::Refused, "."));
    let below = Below::new("state").unwrap();
    let refused = listing(Some(below)).await.unwrap_err();
    assert_eq!(
        (refused.reason(), refused.path()),
        (FilesErrorKind::Refused, "state")
    );
}

#[tokio::test(flavor = "current_thread")]
async fn a_listing_is_handed_the_place_it_was_asked_for() {
    let below = Below::new("state/sessions").unwrap();
    let asked = blocking_at(Some(below), |place| Ok(place.as_str().to_owned()));
    assert_eq!(asked.await, Ok("state/sessions".to_owned()));
    let root = blocking_at(None, |place| Ok(place.as_str().to_owned()));
    assert_eq!(root.await, Ok(".".to_owned()));
}

#[test]
fn a_file_let_go_of_is_taken_away_by_a_thread_for_blocking_work() {
    let made = Scratch::new("lunarlight-moth-tokio-files-let-go").unwrap();
    let files = TokioFiles::new(Directory::new(made.path()));
    let at = Below::new("photo.png").unwrap();
    let left = || made.path().read_dir().unwrap().count();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .max_blocking_threads(1)
        .build()
        .unwrap();
    runtime.block_on(async {
        let mut staged = files.stage(&at, Kept::PRIVATE).await.unwrap();
        staged.add_boxed(b"half".to_vec()).await.unwrap();
        // While the one thread for blocking work is held, nothing is taken away.
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let held = tokio::task::spawn_blocking(move || wait.recv().is_err());
        drop(staged);
        assert_eq!(left(), 1);
        drop(go);
        assert!(held.await.unwrap());
        // It does what it is handed in turn.
        tokio::task::spawn_blocking(|| ()).await.unwrap();
        assert_eq!(left(), 0);
    });
}

#[tokio::test(flavor = "current_thread")]
async fn a_file_let_go_of_half_written_is_taken_from_the_disk() {
    let made = Scratch::new("lunarlight-moth-tokio-files-staged").unwrap();
    let files = TokioFiles::new(Directory::new(made.path()));
    let files = files.writing_as("notes").unwrap();
    let at = Below::new("photo.png").unwrap();
    let mut staged = files.stage(&at, Kept::PRIVATE).await.unwrap();
    staged.add_boxed(b"half".to_vec()).await.unwrap();
    let left = || made.path().read_dir().unwrap().count();
    assert_eq!(left(), 1);
    drop(staged);
    for _ in 0..1000 {
        if left() == 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert_eq!(left(), 0);
    let now = SystemTime::try_from(SystemClock.now()).unwrap();
    assert_eq!(files.sweep(now, 1).await, Ok(0));
}

#[tokio::test(flavor = "current_thread")]
async fn a_sweep_takes_away_what_its_directory_was_told_is_its_own() {
    let made = Scratch::new("lunarlight-moth-tokio-files-swept").unwrap();
    for left in [".a.notes.1.2.writing", ".a.other.1.2.writing"] {
        made.write(left, b"half").unwrap();
    }
    let later = SystemTime::try_from(SystemClock.now())
        .unwrap()
        .checked_add(std::time::Duration::from_hours(1))
        .unwrap();
    let files = TokioFiles::new(Directory::new(made.path()));
    let unnamed = files.sweep(later, 9).await;
    assert_eq!(unnamed.unwrap_err().kind(), "unsupported");
    let misnamed = files.clone().writing_as("no.tes");
    assert_eq!(misnamed.unwrap_err().kind(), "refused");
    let ours = files.clone().writing_as("notes").unwrap();
    assert_eq!(ours.sweep(later, 9).await, Ok(1));
    assert_eq!(files.sweeping_every_writer().sweep(later, 9).await, Ok(1));
}

#[test]
fn a_file_whose_read_nobody_waited_for_is_read_no_more() {
    let made = Scratch::new("lunarlight-moth-tokio-files-opened").unwrap();
    let files = TokioFiles::new(Directory::new(made.path()));
    let at = Below::new("photo.png").unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .max_blocking_threads(1)
        .build()
        .unwrap();
    runtime.block_on(async {
        let written = files.write(&at, b"kept".to_vec(), Kept::PRIVATE).await;
        written.unwrap();
        let mut file = files.open(&at).await.unwrap().unwrap();
        // The one thread for blocking work is held until the read is let go of.
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let held = tokio::task::spawn_blocking(move || wait.recv().is_err());
        assert!(lunarlight_port::poll_once(file.read_boxed(0, 4)).is_pending());
        drop(go);
        assert!(held.await.unwrap());
        let refused = file.read_boxed(0, 4).await.unwrap_err();
        assert_eq!(refused.detail(), "the file is no longer being read");
    });
}
