//! The files of one commit, read on each forge whatever its branch is at.

use std::time::SystemTime;

use lunarlight_files::{Cursor, Files, FilesErrorKind, Kept, PassingRule, Place, Walk};
use lunarlight_files_forge::{BranchFiles, CommitFiles};
use lunarlight_forge::Forge;
use lunarlight_testkit::conformance::{READ_ONLY_FILES, read_only_files_conformance};

use super::stand::Stand;
use super::{FORGES, below, driven};

/// A commit's id that no commit of the stand-in has.
const NOWHERE: &str = "ffffffffffffffffffffffffffffffffffffffff";

fn of<'a>(stand: &'a Stand, sha: &str) -> CommitFiles<&'a Stand> {
    CommitFiles::new(stand.repository(), sha, stand).unwrap()
}

/// The requests that read files on `forge`: its queries, its listings of a
/// tree, and its reads of one file.
fn reads(stand: &Stand, forge: Forge) -> [usize; 3] {
    let (tree, file) = match forge {
        Forge::GitLab => ("GET /repository/tree", "GET /repository/files/"),
        Forge::GitHub | Forge::Forgejo => ("GET /git/trees/", "GET /contents/"),
    };
    [
        stand.count("POST /graphql"),
        stand.count(tree),
        stand.count(file),
    ]
}

#[test]
fn many_files_are_read_as_at_the_commit_in_as_few_requests_as_a_branch_s() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("a/one", b"1");
        let sha = stand.put("a/two", b"2");
        // The branch moves on, and the commit does not.
        stand.put("a/one", b"another");
        let files = of(&stand, &sha);
        assert_eq!(files.commit(), sha);
        let paths = [below("a/two"), below("a/one"), below("a/three")];
        let read = driven(files.read_many(&paths, 16)).unwrap();
        assert_eq!(read, [Some(b"2".to_vec()), Some(b"1".to_vec()), None]);
        let asked = match forge {
            Forge::GitHub => [1, 1, 0],
            Forge::GitLab | Forge::Forgejo => [0, 1, 2],
        };
        assert_eq!(reads(&stand, forge), asked, "{forge:?}");
        // Neither the branch's head nor the commit is asked for.
        assert_eq!(stand.asked().len(), asked.iter().sum::<usize>());
        assert_eq!(driven(files.read_many(&[], 16)).unwrap(), Vec::new());
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn each_call_reads_the_commit_and_no_name_is_kept_from_it() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("a/.gitkeep", b"");
        stand.put(".guard/x", b"g");
        let sha = stand.put("a/b/one", b"1");
        stand.put("a/later", b"2");
        let files = of(&stand, &sha);
        let read = |path: &str| driven(files.read(&below(path), 16)).unwrap();
        assert_eq!(read("a/b/one"), Some(b"1".to_vec()), "{forge:?}");
        assert_eq!(read("a/.gitkeep"), Some(Vec::new()), "{forge:?}");
        assert_eq!(read(".guard/x"), Some(b"g".to_vec()), "{forge:?}");
        assert!(driven(files.exists(&below("a/b"))).unwrap());
        let listed = driven(files.list(Place::Root, 16)).unwrap().unwrap();
        let names: Vec<&str> = listed.iter().map(lunarlight_files::Entry::name).collect();
        assert_eq!(names, [".guard", "README.md", "a"], "{forge:?}");
        let modified = driven(files.modified(&below("a"))).unwrap().unwrap();
        assert!(modified > SystemTime::UNIX_EPOCH, "{forge:?}");
        // A path that is not there is nothing, once the commit is known to
        // be: it is asked for once.
        assert_eq!(read("a/later"), None, "{forge:?}");
        let asked = stand.count("/commits/");
        assert_eq!(asked, 1, "{forge:?}");
        assert_eq!(driven(files.list(Place::Below(&below("c")), 9)), Ok(None));
        assert_eq!(driven(files.modified(&below("c"))), Ok(None), "{forge:?}");
        assert!(!driven(files.exists(&below("c"))).unwrap(), "{forge:?}");
        assert_eq!(stand.count("/commits/"), asked, "{forge:?}");
        let inner = of(&stand, &sha).below(&below("a/b"));
        assert_eq!(
            driven(inner.read(&below("one"), 16)).unwrap(),
            Some(b"1".to_vec())
        );
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_walk_names_every_file_of_the_commit_page_by_page() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("a/.gitkeep", b"");
        let sha = stand.put("a/one", b"1");
        stand.put("a/two", b"2");
        let files = of(&stand, &sha);
        let (mut after, mut found) = (Cursor::start(), Vec::new());
        for _ in 0..4 {
            let page = driven(files.walk(Place::Root, Walk::deep().by(1), &after));
            let page = page.unwrap().unwrap();
            found.extend(page.found().iter().map(|one| one.path().to_string()));
            let Some(next) = page.next() else { break };
            after = next.clone();
        }
        assert_eq!(found, ["README.md", "a/.gitkeep", "a/one"], "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_commit_that_is_not_there_is_refused_and_never_read_as_holding_nothing() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = of(&stand, NOWHERE);
        let path = below("README.md");
        let paths = [path.clone(), below("a")];
        let refusals = [
            driven(files.read(&path, 16)).map(|_| ()),
            driven(files.read_many(&paths, 16)).map(|_| ()),
            driven(files.exists(&path)).map(|_| ()),
            driven(files.list(Place::Root, 16)).map(|_| ()),
            driven(files.walk(Place::Root, Walk::deep(), &Cursor::start())).map(|_| ()),
            driven(files.modified(&path)).map(|_| ()),
        ];
        for refused in refusals {
            let refused = refused.unwrap_err();
            assert_eq!(refused.reason(), FilesErrorKind::Absent, "{forge:?}");
            assert_eq!(refused.path(), ".");
            assert_eq!(
                refused.detail(),
                "the commit is not there, or the token is not shown it"
            );
        }
    }
}

#[test]
fn a_forge_that_fails_as_it_is_asked_for_the_commit_is_told() {
    let stand = Stand::new(Forge::GitHub);
    stand.answering("/commits/", 503, "{}");
    let refused = driven(of(&stand, NOWHERE).read(&below("a"), 16)).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Unavailable);
}

#[test]
fn a_commit_is_named_by_its_whole_id_alone() {
    let stand = Stand::new(Forge::GitHub);
    for named in ["", "main", "abc1234", &NOWHERE.to_uppercase()] {
        let refused = CommitFiles::new(stand.repository(), named, &stand).map(|_| ());
        let refused = refused.unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Refused, "{named:?}");
        assert_eq!(refused.detail(), "the commit is not named by its whole id");
    }
    let shown = format!("{:?}", of(&stand, NOWHERE).below(&below("a/b")));
    assert_eq!(
        shown,
        format!(
            "CommitFiles {{ forge: GitHub, repository: \"acme/app\", commit: \"{NOWHERE}\", \
             root: \"a/b\", .. }}"
        )
    );
    let reading = format!("{:?}", of(&stand, NOWHERE).below(&below("a/b")).read_only());
    assert_eq!(reading, format!("ReadOnlyCommitFiles({shown})"));
    // A cursor of a branch's walk is not taken by a commit's.
    let branch = BranchFiles::new(stand.repository(), super::stand::BRANCH, &stand).unwrap();
    let sha = stand.put("a", b"1");
    let start = Cursor::start();
    let walked = Files::walk(&branch, Place::Root, Walk::deep().by(1), &start);
    let walked = driven(walked).unwrap().unwrap();
    let next = walked.next().unwrap();
    let refused = driven(of(&stand, &sha).walk(Place::Root, Walk::deep().by(1), next));
    assert_eq!(refused.unwrap_err().reason(), FilesErrorKind::BadCursor);
}

#[test]
fn a_commit_s_files_pass_the_suite_of_files_that_only_read() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let mut sha = String::new();
        for (path, contents) in READ_ONLY_FILES {
            sha = stand.put(path, contents);
        }
        // What the branch holds after it is not the commit's.
        stand.put("lunarlight-conformance/read-only/a", b"later");
        let files = of(&stand, &sha).read_only();
        for run in 0..2 {
            let passed = driven(read_only_files_conformance().run(&files));
            assert!(passed.is_ok(), "{forge:?}, run {run}: {passed:?}");
        }
        assert_eq!(files.commit_files().commit(), sha);
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_change_of_a_commit_s_files_asks_the_forge_nothing() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let sha = stand.put("a", b"1");
        let (head, messages) = (stand.head(), stand.messages());
        let files = of(&stand, &sha).read_only();
        let (at, to) = (below("a"), below("b"));
        let contents = || b"2".to_vec();
        let refusals = [
            driven(files.write(&at, contents(), Kept::PRIVATE)),
            driven(files.create(&to, contents(), Kept::PRIVATE)).map(|_| ()),
            driven(files.remove(&at)).map(|_| ()),
            driven(files.rename(&at, &to, Kept::PRIVATE)).map(|_| ()),
            driven(files.make_directory(&to, Kept::PRIVATE)).map(|_| ()),
            driven(files.remove_directory(&to)).map(|_| ()),
        ];
        for refused in refusals {
            let refused = refused.unwrap_err();
            assert_eq!(refused.reason(), FilesErrorKind::Unsupported);
            assert_eq!(
                refused.detail(),
                "a commit never changes: its files are only read"
            );
        }
        assert_eq!(stand.asked(), Vec::<String>::new(), "{forge:?}");
        assert_eq!((stand.head(), stand.messages()), (head, messages));
    }
}

/// A rule passes over a directory a walk comes to, and never over one that is
/// named: to a read, or as the directory that is walked.
#[test]
fn what_is_below_a_dotted_directory_is_read_where_it_is_named() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let sha = stand.put(".state/x", b"1");
        let files = of(&stand, &sha);
        let (at, state) = (below(".state/x"), below(".state"));
        assert_eq!(driven(files.read(&at, 8)).unwrap(), Some(b"1".to_vec()));
        let many = driven(files.read_many(std::slice::from_ref(&at), 8));
        assert_eq!(many.unwrap(), [Some(b"1".to_vec())], "{forge:?}");
        let walk = Walk::deep().passing_over_by(PassingRule::DOTTED);
        for (directory, named) in [
            (Place::Root, "README.md"),
            (Place::Below(&state), ".state/x"),
        ] {
            let walked = driven(files.walk(directory, walk, &Cursor::start()));
            let walked = walked.unwrap().unwrap();
            let found: Vec<&str> = walked
                .found()
                .iter()
                .map(|one| one.path().as_str())
                .collect();
            assert_eq!(found, [named], "{forge:?}");
        }
    }
}
