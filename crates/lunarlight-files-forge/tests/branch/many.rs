//! Many files read at one commit, in few requests.

use lunarlight_files::FilesErrorKind;
use lunarlight_files_forge::Held;
use lunarlight_forge::Forge;

use super::stand::Stand;
use super::{FORGES, below, driven, files};

/// The request that reads one file on `forge`, by its method and path.
fn one_read_of(forge: Forge) -> &'static str {
    match forge {
        Forge::GitLab => "GET /repository/files/",
        Forge::GitHub | Forge::Forgejo => "GET /contents/",
    }
}

/// The request that lists a tree on `forge`, by its method and path.
fn tree_of(forge: Forge) -> &'static str {
    match forge {
        Forge::GitLab => "GET /repository/tree",
        Forge::GitHub | Forge::Forgejo => "GET /git/trees/",
    }
}

#[test]
fn the_head_and_the_tree_are_asked_once_and_a_blob_read_once() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("locale/en.json", br#"{"hello":"Hello"}"#);
        stand.put("locale/nl.json", br#"{"hello":"Hallo"}"#);
        stand.put("locale/same.json", br#"{"hello":"Hello"}"#);
        let handle = files(&stand);
        let named = [
            "locale/en.json",
            "locale/nl.json",
            "locale/same.json",
            "locale/de.json",
            "gone/de.json",
        ];
        let paths: Vec<_> = named.iter().map(|path| below(path)).collect();
        let held = driven(handle.held_many(&paths, 1024)).unwrap();
        let contents: Vec<Option<&[u8]>> = held
            .iter()
            .map(|held| held.as_ref().map(Held::contents))
            .collect();
        let (english, dutch) = (&br#"{"hello":"Hello"}"#[..], &br#"{"hello":"Hallo"}"#[..]);
        assert_eq!(
            contents,
            [Some(english), Some(dutch), Some(english), None, None],
            "{forge:?}"
        );
        for (held, path) in held.iter().zip(named).take(3) {
            let revision = held
                .as_ref()
                .map(|held| held.revision().as_str().to_owned());
            assert_eq!(revision, stand.revision(path), "{forge:?} {path}");
        }
        assert_eq!(stand.count("/branches/"), 1, "{forge:?}");
        assert_eq!(stand.count(tree_of(forge)), 1, "{forge:?}");
        // GitHub reads every file in one query; Forgejo the two blobs, each
        // once; GitLab each file, whose revision is its own last commit.
        let (queries, reads) = match forge {
            Forge::GitHub => (1, 0),
            Forge::Forgejo => (0, 2),
            Forge::GitLab => (0, 3),
        };
        assert_eq!(stand.count("POST /graphql"), queries, "{forge:?}");
        assert_eq!(stand.count(one_read_of(forge)), reads, "{forge:?}");

        // Read again at the same commit, the tree is the one kept, and on
        // GitHub and Forgejo so is every blob.
        let again = driven(handle.held_many(&paths, 1024)).unwrap();
        assert_eq!(again, held, "{forge:?}");
        assert_eq!(stand.count("/branches/"), 2, "{forge:?}");
        assert_eq!(stand.count(tree_of(forge)), 1, "{forge:?}");
        let reads = if forge == Forge::GitLab { 6 } else { reads };
        assert_eq!(stand.count("POST /graphql"), queries, "{forge:?}");
        assert_eq!(stand.count(one_read_of(forge)), reads, "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_read_of_many_is_refused_as_a_read_of_any_one_is() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("locale/en.json", b"Hello");
        let handle = files(&stand);
        for (path, most, refused) in [
            ("locale", 1024, FilesErrorKind::Escaped),
            ("README.md/x", 1024, FilesErrorKind::Escaped),
            ("locale/en.json", 4, FilesErrorKind::TooLarge),
        ] {
            let paths = [below("locale/en.json"), below(path)];
            let answer = driven(handle.held_many(&paths, most));
            assert_eq!(answer.unwrap_err().reason(), refused, "{forge:?} {path}");
        }
        let marker = [below("locale/.gitkeep")];
        let answer = driven(handle.held_many(&marker, 1024));
        assert_eq!(answer.unwrap_err().reason(), FilesErrorKind::Refused);
        assert_eq!(driven(handle.held_many(&[], 1024)).unwrap(), Vec::new());
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_branch_that_is_not_there_holds_nothing_at_any_path() {
    for forge in FORGES {
        let stand = Stand::without_branch(forge);
        let handle = files(&stand);
        let paths = [below("a"), below("b/c")];
        let held = driven(handle.held_many(&paths, 1024)).unwrap();
        assert_eq!(held, [None, None], "{forge:?}");
    }
}

#[test]
fn a_tree_cut_short_is_looked_through_path_by_path() {
    let stand = Stand::new(Forge::GitHub);
    for at in 0..5 {
        stand.put(&format!("deep/{at}"), format!("{at}").as_bytes());
    }
    stand.cutting(2);
    let handle = files(&stand);
    let paths = [below("deep/3"), below("deep/9")];
    let held = driven(handle.held_many(&paths, 1024)).unwrap();
    let contents: Vec<Option<&[u8]>> = held
        .iter()
        .map(|held| held.as_ref().map(Held::contents))
        .collect();
    assert_eq!(contents, [Some(&b"3"[..]), None]);
    assert_eq!(stand.count("POST /graphql"), 1);
    assert_eq!(stand.strays(), Vec::<String>::new());
}

/// What a read of many finds at `path`, of at most `most` bytes, in
/// `handle`, each path's contents where it holds a file.
fn contents_of(
    handle: &lunarlight_files_forge::BranchFiles<&Stand>,
    paths: &[&str],
    most: u64,
) -> Result<Vec<Option<Vec<u8>>>, lunarlight_files::FilesError> {
    let paths: Vec<_> = paths.iter().map(|path| below(path)).collect();
    let held = driven(handle.held_many(&paths, most))?;
    Ok(held
        .into_iter()
        .map(|held| held.map(|held| held.contents().to_vec()))
        .collect())
}

#[test]
fn a_file_as_long_as_the_bound_is_read() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("a", b"Hello");
        let handle = files(&stand);
        let held = contents_of(&handle, &["a"], 5).unwrap();
        assert_eq!(held, [Some(b"Hello".to_vec())], "{forge:?}");
    }
}

#[test]
fn what_the_forge_reads_at_a_file_the_tree_names_is_what_it_comes_to() {
    for (status, body, refused) in [
        (
            200,
            "[]",
            Some((FilesErrorKind::Escaped, "a link or a submodule")),
        ),
        (
            200,
            r#"{"type":"file","sha":"s","size":1,"content":null}"#,
            Some((FilesErrorKind::Refused, "raise the API's limits")),
        ),
        (404, r#"{"message":"Not Found"}"#, None),
    ] {
        let stand = Stand::new(Forge::Forgejo);
        stand.put("a", b"1");
        stand.answering(one_read_of(Forge::Forgejo), status, body);
        let handle = files(&stand);
        let found = contents_of(&handle, &["a"], 1024);
        match refused {
            Some((kind, said)) => {
                let error = found.unwrap_err();
                assert_eq!(error.reason(), kind, "{body}");
                assert!(error.detail().contains(said), "{body}: {}", error.detail());
            }
            None => assert_eq!(found.unwrap(), [None], "{body}"),
        }
    }
}

#[test]
fn a_file_answered_as_another_blob_than_the_tree_names_is_not_kept() {
    let stand = Stand::new(Forge::Forgejo);
    stand.put("a", b"one");
    stand.answering(
        one_read_of(Forge::Forgejo),
        200,
        r#"{"type":"file","encoding":"base64","path":"a","size":3,"content":"b25l","sha":"0000000000000000000000000000000000000000"}"#,
    );
    let handle = files(&stand);
    for _ in 0..2 {
        let held = contents_of(&handle, &["a"], 1024).unwrap();
        assert_eq!(held, [Some(b"one".to_vec())]);
    }
    assert_eq!(stand.count(one_read_of(Forge::Forgejo)), 2);
}

#[test]
fn a_kept_blob_past_the_bound_is_refused_where_the_tree_says_no_size() {
    let stand = Stand::new(Forge::GitHub);
    stand.put("a", b"Hello");
    let handle = files(&stand);
    assert_eq!(
        contents_of(&handle, &["a"], 1024).unwrap(),
        [Some(b"Hello".to_vec())]
    );
    stand.put("b", b"moves the head on");
    let sha = stand.revision("a").unwrap();
    let tree = format!(
        r#"{{"sha":"t","truncated":false,"tree":[{{"path":"a","mode":"100644","type":"blob","sha":"{sha}"}}]}}"#
    );
    stand.answering(
        tree_of(Forge::GitHub),
        200,
        Box::leak(tree.into_boxed_str()),
    );
    let refused = contents_of(&handle, &["a"], 4).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::TooLarge);
    assert_eq!(stand.count("POST /graphql"), 1);
}

#[test]
fn a_tree_that_is_not_there_holds_nothing_at_any_path() {
    let stand = Stand::new(Forge::GitHub);
    stand.answering(tree_of(Forge::GitHub), 404, r#"{"message":"Not Found"}"#);
    let handle = files(&stand);
    assert_eq!(
        contents_of(&handle, &["README.md", "a/b"], 1024).unwrap(),
        [None, None]
    );
    assert_eq!(stand.count("POST /graphql"), 0);
}

#[test]
fn a_directory_and_a_link_are_told_apart_in_a_whole_tree_and_in_one_cut_short() {
    for cut in [false, true] {
        let stand = Stand::new(Forge::GitHub);
        for at in 0..5 {
            stand.put(&format!("deep/{at}"), format!("{at}").as_bytes());
        }
        stand.planted("deep/link", b"../README.md", "120000");
        if cut {
            stand.cutting(2);
        }
        let handle = files(&stand);
        for (path, said) in [
            ("deep", "a directory stands at its name"),
            ("deep/link", "a link or a submodule stands at its name"),
        ] {
            let refused = contents_of(&handle, &[path], 1024).unwrap_err();
            assert_eq!(refused.reason(), FilesErrorKind::Escaped, "{cut} {path}");
            assert_eq!(refused.detail(), said, "{cut} {path}");
        }
    }
}
