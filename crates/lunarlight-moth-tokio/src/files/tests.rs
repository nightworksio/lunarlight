use lunarlight_testkit::Scratch;
use lunarlight_testkit::conformance::files_conformance;

use super::*;

#[tokio::test(flavor = "current_thread")]
async fn a_directory_on_blocking_threads_passes_again_and_again() {
    let made = Scratch::new("lunarlight-moth-tokio-files").unwrap();
    let files = TokioFiles::new(Directory::new(made.path()));
    assert_eq!(files.directory().root(), made.path());
    for _ in 0..2 {
        assert_eq!(files_conformance().run(&files).await, Ok(()));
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
