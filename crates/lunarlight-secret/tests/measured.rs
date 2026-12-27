//! How often the rules of a path are wrong, over paths and tokens made up by
//! kind: `fixtures/paths.json` holds thirty of each or more, and how many of them are
//! answered otherwise than a reader would want. A rule that is changed changes
//! a count here, on the side it helps and on the side it costs.
//!
//! A token has a seam in it, `<>`, which is taken out before it is asked: a
//! secret scanner would otherwise take one for a vendor's.

#![cfg(test)]

use lunarlight_secret::withheld::path_without_credentials;
use serde::Deserialize;

/// Paths of one kind.
#[derive(Deserialize)]
struct Group {
    /// What they are.
    kind: String,
    /// Whether each holds a credential, its longest segment, or none.
    credential: bool,
    /// How many are answered otherwise: a credential that is shown, or a path
    /// that holds none and loses something.
    wrong: usize,
    /// The paths.
    paths: Vec<String>,
}

impl Group {
    /// Whether `path` is answered otherwise than a reader would want.
    fn is_wrong(&self, path: &str) -> bool {
        let shown = path_without_credentials(path);
        if self.credential {
            let held = path.split('/').max_by_key(|segment| segment.len()).unwrap();
            shown.contains(held)
        } else {
            shown != path
        }
    }
}

#[test]
fn the_rules_of_a_path_are_wrong_as_often_as_written_down() {
    let kinds: Vec<Group> = serde_json::from_str(include_str!("../fixtures/paths.json")).unwrap();
    assert!(kinds.iter().any(|kind| kind.credential));
    assert!(kinds.iter().any(|kind| !kind.credential));
    for kind in &kinds {
        let wrong: Vec<String> = kind
            .paths
            .iter()
            .map(|path| path.replace("<>", ""))
            .filter(|path| kind.is_wrong(path))
            .collect();
        assert_eq!(wrong.len(), kind.wrong, "{}: {wrong:#?}", kind.kind);
    }
}
