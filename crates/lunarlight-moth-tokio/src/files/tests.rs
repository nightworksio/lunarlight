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
