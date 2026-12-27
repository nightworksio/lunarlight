//! The records of an instance that came to its end though no step of its run
//! asked for them, and the mark of its end that keeps their names.
//!
//! They are the steps of another version of the application: one this version
//! has not, or names otherwise, so that its work was not done by this one, or
//! was done twice.

use std::collections::{BTreeSet, HashSet};

use crate::name::{InstanceId, WorkflowName};

/// How many steps nobody asked for the mark of an instance's end names: the
/// first few say which version it was, and an instance may have thousands.
const MOST_UNASKED: usize = 16;

/// The step a journal's key is of: its name and its turn, as `charge-1` is of
/// `charge-1/2/wait`. A step's name holds no `/`.
pub(super) fn step_of(key: &str) -> &str {
    key.split_once('/').map_or(key, |(step, _)| step)
}

/// The steps that have a record among `keys`, the keys of the steps of one
/// start, and that none of `asked` is, in order. A wait for another version is
/// no step.
pub(super) fn unasked(keys: &[Vec<String>], asked: &HashSet<String>) -> Vec<String> {
    let recorded = keys.iter().filter_map(|key| key.last());
    let steps: BTreeSet<&str> = recorded
        .filter(|key| !key.contains("/unread/"))
        .map(|key| step_of(key))
        .filter(|step| !asked.contains(*step))
        .collect();
    steps.into_iter().map(str::to_owned).collect()
}

/// The mark of the end of the start `start`: its name, and then the first of
/// `unasked`, a line each, as no step's name holds the end of one.
pub(super) fn mark(start: &str, unasked: &[String]) -> Vec<u8> {
    let steps = unasked.iter().take(MOST_UNASKED).map(String::as_str);
    let lines: Vec<&str> = std::iter::once(start).chain(steps).collect();
    lines.join("\n").into_bytes()
}

/// The start `mark` is the end of, and the steps it names; `None` where it is
/// no text.
pub(super) fn marked(mark: &[u8]) -> Option<(String, Vec<String>)> {
    let mut lines = std::str::from_utf8(mark).ok()?.split('\n');
    let start = lines.next()?.to_owned();
    Some((start, lines.map(str::to_owned).collect()))
}

/// What an operator is told of the instance `id` of `workflow`, which came to
/// its end with records of `unasked`: their names, and none of their values.
pub(super) fn told(workflow: &WorkflowName, id: &InstanceId, unasked: &[String]) -> String {
    let named: Vec<String> = unasked
        .iter()
        .take(MOST_UNASKED)
        .map(|step| format!("`{step}`"))
        .collect();
    let more = match unasked.len().saturating_sub(MOST_UNASKED) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    format!(
        "the instance `{id}` of `{workflow}` came to its end, and this version asked for none of the steps recorded as {}{more}",
        named.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(steps: &[&str]) -> Vec<Vec<String>> {
        let key = |step: &&str| vec!["steps".to_owned(), (*step).to_owned()];
        steps.iter().map(key).collect()
    }

    #[test]
    fn a_step_nobody_asked_for_is_named_once_and_a_wait_for_a_version_never() {
        let recorded = keys(&[
            "wrap-1/1",
            "wrap-1/1/wait",
            "wrap-1/2",
            "charge-1/1",
            "nap-1",
            "cool-1",
            "input/unread/1/wait",
            "charge-1/unread/1/wait",
        ]);
        let asked = HashSet::from(["charge-1", "nap-1"].map(str::to_owned));
        assert_eq!(unasked(&recorded, &asked), ["cool-1", "wrap-1"]);
        assert_eq!(unasked(&[], &asked), Vec::<String>::new());
    }

    #[test]
    fn a_mark_keeps_its_start_and_the_first_steps_nobody_asked_for() {
        let read = |mark: &[u8]| marked(mark).unwrap();
        assert_eq!(read(&mark("s1", &[])), ("s1".to_owned(), Vec::new()));
        let many: Vec<String> = (10..27).map(|turn| format!("item-{turn}")).collect();
        let (start, steps) = read(&mark("s1", &many));
        assert_eq!((start.as_str(), steps.len()), ("s1", MOST_UNASKED));
        assert_eq!(steps.last().unwrap(), "item-25");
        assert_eq!(marked(b"\xff"), None);
    }

    #[test]
    fn what_is_told_names_the_first_steps_and_counts_the_rest() {
        let workflow = WorkflowName::new("orders").unwrap();
        let id = InstanceId::new("o-1").unwrap();
        let opening = "the instance `o-1` of `orders` came to its end, and this version asked for none of the steps recorded as ";
        let two = ["cool-1", "wrap-1"].map(str::to_owned);
        let said = told(&workflow, &id, &two);
        assert_eq!(said, format!("{opening}`cool-1`, `wrap-1`"));
        let many: Vec<String> = (10..27).map(|turn| format!("item-{turn}")).collect();
        let said = told(&workflow, &id, &many);
        assert!(said.ends_with("`item-25` and 1 more"), "{said}");
    }
}
