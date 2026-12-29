use lunarlight_http::{Flow, Step};
use lunarlight_testkit::exchange::response;

use super::*;
use crate::api::{Api, Limits};
use crate::error::Kind;
use crate::list::Listed;
use crate::testing::{answered, asked, first};

fn url(flow: List<Entry>) -> String {
    first(flow).url.expose().to_string()
}

#[test]
fn a_tree_is_asked_for_below_its_path_each_forge_its_own_way() {
    let github = Api::github().repository("a/b").unwrap();
    assert_eq!(
        url(github.tree("feature/x", Some("dir/a b")).unwrap()),
        "https://api.github.com/repos/a/b/git/trees/feature%2Fx:dir/a%20b?recursive=1"
    );
    assert_eq!(
        url(github.tree("main", None).unwrap()),
        "https://api.github.com/repos/a/b/git/trees/main?recursive=1"
    );
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    assert_eq!(
        url(forgejo.tree("main", Some("d")).unwrap()),
        "https://codeberg.org/api/v1/repos/a/b/git/trees/main:d?recursive=true&per_page=50"
    );
    let gitlab = Api::gitlab()
        .limits(Limits::default().page(20))
        .repository("a/b")
        .unwrap();
    assert_eq!(
        url(gitlab.tree("feature/x", Some("dir/a b")).unwrap()),
        "https://gitlab.com/api/v4/projects/a%2Fb/repository/tree?path=dir%2Fa+b&ref=feature%2Fx&recursive=true&per_page=20"
    );
    assert_eq!(
        url(gitlab.tree("main", None).unwrap()),
        "https://gitlab.com/api/v4/projects/a%2Fb/repository/tree?ref=main&recursive=true&per_page=20"
    );
    assert_eq!(github.tree("", None).unwrap_err().reason(), Kind::BadName);
    assert_eq!(gitlab.tree("", None).unwrap_err().reason(), Kind::BadName);
    let refused = github.tree("main", Some("/d")).unwrap_err();
    assert_eq!(refused.reason(), Kind::BadPath);
}

fn found(listed: Option<Listed<Entry>>) -> (Vec<(String, String, EntryKind)>, bool) {
    let listed = listed.unwrap();
    let whole = listed.whole();
    let entries = listed
        .into_items()
        .into_iter()
        .map(|entry| {
            (
                entry.path().to_owned(),
                entry.sha().to_owned(),
                entry.kind(),
            )
        })
        .collect();
    (entries, whole)
}

const GITHUB_TREE: &str = r#"{"sha":"t","truncated":false,"tree":[
  {"path":"a","mode":"100644","type":"blob","sha":"1"},
  {"path":"run","mode":"100755","type":"blob","sha":"2"},
  {"path":"to","mode":"120000","type":"blob","sha":"3"},
  {"path":"sub","mode":"040000","type":"tree","sha":"4"},
  {"path":"sub/mod","mode":"160000","type":"commit","sha":"5"},
  {"path":"odd","mode":"100644","type":"tag","sha":"6"}
]}"#;

#[test]
fn github_answers_a_tree_whole_or_cut_short_in_one_page() {
    let github = Api::github()
        .limits(Limits::default().page(2))
        .repository("a/b")
        .unwrap();
    let (entries, whole) =
        found(answered(github.tree("main", Some("d")).unwrap(), 200, GITHUB_TREE).unwrap());
    assert!(whole);
    let expected = [
        ("d/a", "1", EntryKind::File),
        ("d/run", "2", EntryKind::Executable),
        ("d/to", "3", EntryKind::Link),
        ("d/sub", "4", EntryKind::Directory),
        ("d/sub/mod", "5", EntryKind::Submodule),
    ];
    let expected: Vec<_> = expected
        .iter()
        .map(|(path, sha, kind)| ((*path).to_owned(), (*sha).to_owned(), *kind))
        .collect();
    assert_eq!(entries, expected);
    let (entries, _) =
        found(answered(github.tree("main", None).unwrap(), 200, GITHUB_TREE).unwrap());
    assert_eq!(entries.first().map(|entry| entry.0.as_str()), Some("a"));
    let cut = GITHUB_TREE.replace(r#""truncated":false"#, r#""truncated":true"#);
    let (entries, whole) = found(answered(github.tree("main", None).unwrap(), 200, &cut).unwrap());
    assert_eq!((entries.len(), whole), (5, false));
    assert_eq!(
        answered(github.tree("main", Some("gone")).unwrap(), 404, "").unwrap(),
        None
    );
    let unread = answered(github.tree("main", None).unwrap(), 200, "[]");
    assert_eq!(unread.unwrap_err().reason(), Kind::Malformed);
}

/// The trees on Forgejo below `d` asked two entries a page.
const PAGED: &str =
    "GET https://codeberg.org/api/v1/repos/a/b/git/trees/main:d?recursive=true&per_page=2";

/// A page of a tree as Forgejo answers it: `truncated` wherever the whole
/// tree, of `total` entries, is longer than a page, and a file of each
/// path.
fn forgejo_page(truncated: bool, total: usize, paths: &[&str]) -> String {
    let entries: Vec<String> = paths
        .iter()
        .map(|path| format!(r#"{{"path":"{path}","mode":"100644","type":"blob","sha":"{path}"}}"#))
        .collect();
    format!(
        r#"{{"sha":"t","truncated":{truncated},"total_count":{total},"tree":[{}]}}"#,
        entries.join(",")
    )
}

/// The tree below `d` on Forgejo, two entries a page, over `answers`: the
/// requests it sent, and what it found.
fn forgejo_tree(answers: &[(u16, &str)]) -> (Vec<String>, Result<Option<Listed<Entry>>, Error>) {
    let forgejo = Api::codeberg()
        .limits(Limits::default().page(2))
        .repository("a/b")
        .unwrap();
    asked(forgejo.tree("main", Some("d")).unwrap(), answers)
}

/// The paths found and whether they are the whole tree.
fn paths(came: Result<Option<Listed<Entry>>, Error>) -> (Vec<String>, bool) {
    let (entries, whole) = found(came.unwrap());
    (entries.into_iter().map(|entry| entry.0).collect(), whole)
}

#[test]
fn forgejo_s_tree_is_read_on_while_its_pages_have_listed_less_than_it_holds() {
    let first = forgejo_page(true, 3, &["a", "b"]);
    let mut tree = Api::codeberg()
        .limits(Limits::default().page(2))
        .repository("a/b")
        .unwrap()
        .tree("main", Some("d"))
        .unwrap();
    tree.start();
    let Step::Send(next) = tree.answer(response(200, &[], &first)).unwrap() else {
        panic!("the next page is not asked for");
    };
    assert_eq!(
        format!("GET {}", next.url.expose().as_str()),
        format!("{PAGED}&page=2")
    );
    // A page that is `truncated` and counts nothing is read on as any is.
    let uncounted = r#"{"sha":"t","truncated":true,"tree":[{"path":"a","mode":"100644","type":"blob","sha":"1"}]}"#;
    let (sent, came) = forgejo_tree(&[(200, uncounted), (200, &forgejo_page(false, 1, &[]))]);
    assert_eq!(sent, [PAGED.to_owned(), format!("{PAGED}&page=2")]);
    assert_eq!(paths(came), (vec!["d/a".to_owned()], true));
    // Pages that end before they list all it holds are not the whole tree.
    let none = forgejo_page(false, 3, &[]);
    let (sent, came) = forgejo_tree(&[(200, &first), (200, &none)]);
    assert_eq!(sent.len(), 2);
    assert!(!paths(came).1);
}

#[test]
fn forgejo_s_tree_ends_at_the_page_at_which_its_pages_have_listed_all_it_holds() {
    // One page that is not `truncated` is the whole tree.
    let whole = forgejo_page(false, 1, &["a"]);
    let (sent, came) = forgejo_tree(&[(200, &whole)]);
    assert_eq!(sent, [PAGED]);
    assert_eq!(paths(came), (vec!["d/a".to_owned()], true));
    // The last of several pages is `truncated` too, and no page is asked
    // for past it.
    let first = forgejo_page(true, 3, &["a", "b"]);
    let last = forgejo_page(true, 3, &["c"]);
    let (sent, came) = forgejo_tree(&[(200, &first), (200, &last)]);
    assert_eq!(sent, [PAGED.to_owned(), format!("{PAGED}&page=2")]);
    let read = ["d/a", "d/b", "d/c"].map(str::to_owned).to_vec();
    assert_eq!(paths(came), (read, true));
    // Pages that list more than the tree counts, as where it changed
    // between them, end it too.
    let past = forgejo_page(true, 1, &["a", "b"]);
    let (sent, came) = forgejo_tree(&[(200, &past)]);
    assert_eq!(sent, [PAGED]);
    assert_eq!(paths(came).0.len(), 2);
}

#[test]
fn forgejo_s_full_last_page_ends_its_tree_with_no_page_asked_for_after_it() {
    let first = forgejo_page(true, 4, &["a", "b"]);
    let last = forgejo_page(true, 4, &["c", "d"]);
    let (sent, came) = forgejo_tree(&[(200, &first), (200, &last)]);
    assert_eq!(sent, [PAGED.to_owned(), format!("{PAGED}&page=2")]);
    let read = ["d/a", "d/b", "d/c", "d/d"].map(str::to_owned).to_vec();
    assert_eq!(paths(came), (read, true));
}

#[test]
fn gitlab_pages_a_tree() {
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let body = r#"[{"id":"1","name":"x","type":"blob","path":"d/x","mode":"100644"},
                   {"id":"2","name":"e","type":"tree","path":"d/e","mode":"040000"}]"#;
    let (entries, whole) =
        found(answered(gitlab.tree("main", Some("d")).unwrap(), 200, body).unwrap());
    assert_eq!(entries.len(), 2);
    assert_eq!(
        entries.get(1).map(|entry| entry.2),
        Some(EntryKind::Directory)
    );
    assert!(whole);
}

#[test]
fn a_tree_that_is_not_there_is_nothing_by_each_forges_own_status() {
    let on = |forge: Forge| match forge {
        Forge::GitHub => Api::github().repository("a/b").unwrap(),
        Forge::GitLab => Api::gitlab().repository("a/b").unwrap(),
        Forge::Forgejo => Api::codeberg().repository("a/b").unwrap(),
    };
    let cases: [(Forge, &[u16], &[u16]); 3] = [
        (Forge::GitHub, &[404, 422], &[400, 409]),
        (Forge::Forgejo, &[400, 404], &[422, 409]),
        (Forge::GitLab, &[404], &[400, 422]),
    ];
    for (forge, none, refused) in cases {
        for status in none {
            let tree = on(forge).tree("main", None).unwrap();
            assert_eq!(answered(tree, *status, "{}").unwrap(), None, "{status}");
            let alone = on(forge).directory("main", Some("gone")).unwrap();
            assert_eq!(answered(alone, *status, "{}").unwrap(), None, "{status}");
        }
        for status in refused {
            let tree = on(forge).tree("main", None).unwrap();
            let error = answered(tree, *status, "{}").unwrap_err();
            assert_eq!(error.status(), Some(*status), "{forge:?}");
        }
    }
    // Only the first page says it: a later one refused is a refusal.
    let mut tree = on(Forge::Forgejo).tree("main", None).unwrap();
    tree.start();
    let page = r#"{"sha":"t","truncated":true,"tree":[{"path":"x","mode":"100644","type":"blob","sha":"1"}]}"#;
    assert!(matches!(
        tree.answer(response(200, &[], page)),
        Ok(Step::Send(_))
    ));
    let later = tree.answer(response(400, &[], "{}")).unwrap_err();
    assert_eq!(later.status(), Some(400));
}

#[test]
fn each_kind_of_entry_has_its_name() {
    let names: Vec<&str> = EntryKind::ALL.iter().map(|kind| kind.name()).collect();
    assert_eq!(
        names,
        ["file", "executable", "link", "directory", "submodule"]
    );
}

#[test]
fn a_directory_is_asked_for_alone_each_forge_its_own_way() {
    let github = Api::github().repository("a/b").unwrap();
    assert_eq!(
        url(github.directory("main", Some("dir/a b")).unwrap()),
        "https://api.github.com/repos/a/b/git/trees/main:dir/a%20b"
    );
    assert_eq!(
        url(github.directory("main", None).unwrap()),
        "https://api.github.com/repos/a/b/git/trees/main"
    );
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    assert_eq!(
        url(forgejo.directory("main", Some("d")).unwrap()),
        "https://codeberg.org/api/v1/repos/a/b/git/trees/main:d?per_page=50"
    );
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    assert_eq!(
        url(gitlab.directory("main", Some("d")).unwrap()),
        "https://gitlab.com/api/v4/projects/a%2Fb/repository/tree?path=d&ref=main&per_page=100"
    );
    assert_eq!(
        github.directory("", None).unwrap_err().reason(),
        Kind::BadName
    );
    let refused = gitlab.directory("main", Some("../d")).unwrap_err();
    assert_eq!(refused.reason(), Kind::BadPath);
}

#[test]
fn a_blob_s_size_is_read_where_the_forge_says_it() {
    let answered_tree = r#"{"sha":"t","truncated":false,"tree":[
      {"path":"a","mode":"100644","type":"blob","sha":"1","size":12},
      {"path":"run","mode":"100755","type":"blob","sha":"2","size":3},
      {"path":"to","mode":"120000","type":"blob","sha":"3","size":5},
      {"path":"sub","mode":"040000","type":"tree","sha":"4","size":0},
      {"path":"mod","mode":"160000","type":"commit","sha":"5"}
    ]}"#;
    let github = Api::github().repository("a/b").unwrap();
    let listed = answered(github.directory("main", None).unwrap(), 200, answered_tree)
        .unwrap()
        .unwrap();
    let sizes: Vec<Option<u64>> = listed.items().iter().map(Entry::size).collect();
    let expected = [Some(12), Some(3), Some(5), None, None];
    assert_eq!(sizes, expected);
    let read = page(Forge::Forgejo, "", answered_tree.as_bytes()).unwrap();
    let sizes: Vec<Option<u64>> = read.items.iter().map(Entry::size).collect();
    assert_eq!(sizes, expected);
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let body = r#"[{"id":"1","name":"x","type":"blob","path":"x","mode":"100644"}]"#;
    let listed = answered(gitlab.directory("main", None).unwrap(), 200, body)
        .unwrap()
        .unwrap();
    assert_eq!(listed.items()[0].size(), None);
}
