use super::*;

fn revision(text: &str) -> Revision {
    Revision::new(text)
}

#[test]
fn a_read_of_what_a_path_held_before_the_write_is_from_before_it() {
    let remembered = Remembered::default();
    assert_eq!(remembered.get("a/value"), None);
    remembered.wrote("a/value", "c1", None, false);
    let wrote = remembered.get("a/value").unwrap();
    assert_eq!((wrote.commit.as_str(), wrote.gone), ("c1", false));
    assert!(wrote.before(None));
    assert!(!wrote.before(Some(&revision("r1"))));
    remembered.wrote("a/value", "c2", Some(revision("r1")), false);
    remembered.wrote("a/value", "c3", Some(revision("r2")), true);
    let wrote = remembered.get("a/value").unwrap();
    assert_eq!((wrote.commit.as_str(), wrote.gone), ("c3", true));
    for seen in [None, Some(revision("r1")), Some(revision("r2"))] {
        assert!(wrote.before(seen.as_ref()), "{seen:?}");
    }
    assert!(!wrote.before(Some(&revision("r3"))));
    remembered.forget_at("a/value", "c2");
    assert!(remembered.get("a/value").is_some());
    remembered.forget_at("a/value", "c3");
    assert_eq!(remembered.get("a/value"), None);
    remembered.wrote("a/value", "c4", None, false);
    remembered.forget("a/value");
    assert_eq!(remembered.get("a/value"), None);
}

#[test]
fn the_newest_revisions_before_and_paths_are_kept() {
    let remembered = Remembered::default();
    for at in 0..=MOST_BEFORE {
        remembered.wrote("a", "c", Some(revision(&at.to_string())), false);
    }
    let wrote = remembered.get("a").unwrap();
    assert!(!wrote.before(Some(&revision("0"))));
    assert!(wrote.before(Some(&revision("1"))));
    assert!(wrote.before(Some(&revision(&MOST_BEFORE.to_string()))));
    for at in 1..=MOST_PATHS {
        remembered.wrote(&format!("p/{at}"), "c", None, false);
    }
    assert_eq!(remembered.get("a"), None);
    assert!(remembered.get("p/1").is_some());
    remembered.wrote("q", "c", None, false);
    assert_eq!(remembered.get("p/1"), None);
    assert!(remembered.get("p/2").is_some());
}

#[test]
fn the_paths_below_a_directory_are_those_under_it() {
    let remembered = Remembered::default();
    for path in ["s/a/value", "s/b/value", "sa/value", "t/value"] {
        remembered.wrote(path, "c", None, false);
    }
    let below = |directory: &str| {
        let paths: Vec<String> = remembered
            .below(directory)
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        paths
    };
    assert_eq!(below("s"), ["s/a/value", "s/b/value"]);
    assert_eq!(below("s/a"), ["s/a/value"]);
    assert_eq!(below("").len(), 4);
    assert_eq!(below("u"), Vec::<String>::new());
}

#[test]
fn many_written_at_once_are_all_kept_and_then_one_forgotten_a_write() {
    let remembered = Remembered::default();
    assert_eq!(remembered.last(), None);
    let made = (0..=MOST_PATHS).map(|at| format!("p/{at}")).collect();
    remembered.wrote_many(made, "c1");
    assert_eq!(remembered.below("p").len(), MOST_PATHS + 1);
    let first = remembered.get("p/0").unwrap();
    assert_eq!((first.commit.as_str(), first.gone), ("c1", false));
    assert!(first.before(None));
    remembered.wrote("q", "c2", None, false);
    assert_eq!(remembered.get("p/0"), None);
    assert_eq!(remembered.below("").len(), MOST_PATHS + 1);
    assert_eq!(remembered.last().as_deref(), Some("c2"));
    // A commit that made nothing of the store's is its last all the same.
    remembered.wrote_many(Vec::new(), "c3");
    assert_eq!(remembered.last().as_deref(), Some("c3"));
}
