//! A key renamed wherever the file writes it, the value under it kept as
//! it was.

use super::*;

/// Renames what `path` of `text` names to `key` and answers the text it
/// becomes, which a TOML reader reads as `text` with the value under its
/// new key and nothing else changed.
#[track_caller]
pub(super) fn renamed(text: &str, path: &[&str], key: &str) -> String {
    let mut file = read(text);
    let mut expected = oracle(text);
    let mut whole = Read::Table(expected.clone());
    let mut moved = &whole;
    for step in path {
        moved = match moved {
            Read::Table(table) => &table[*step],
            Read::Array(items) => &items[step.parse::<usize>().unwrap()],
            other => panic!("{other:?}"),
        };
    }
    let moved = moved.clone();
    let (last, parent) = path.split_last().unwrap();
    changed(&mut expected, path, None);
    let mut to = parent.to_vec();
    to.push(key);
    changed(&mut expected, &to, Some(moved));
    whole = Read::Table(expected);
    file.rename(path, key)
        .unwrap_or_else(|error| panic!("{text:?} {path:?}: {error:?}"));
    let written = file.text().to_owned();
    assert_eq!(Read::Table(oracle(&written)), whole, "{written:?} {last}");
    written
}

#[test]
fn a_key_is_renamed_wherever_the_file_writes_it() {
    assert_eq!(renamed("a = 1 # one\n", &["a"], "b"), "b = 1 # one\n");
    assert_eq!(renamed("a = 1\n", &["a"], "b c"), "\"b c\" = 1\n");
    assert_eq!(
        renamed("[t]\nx = 1\n[t.u]\n[v.t]\n", &["t"], "s"),
        "[s]\nx = 1\n[s.u]\n[v.t]\n"
    );
    assert_eq!(
        renamed("a.b = 1\nc = 2\na.\"d\" = 3\n[x]\n", &["a"], "e"),
        "e.b = 1\nc = 2\ne.\"d\" = 3\n[x]\n"
    );
    assert_eq!(
        renamed("[[p]]\nn = 1\n[p.s]\n[[p]]\n", &["p"], "q"),
        "[[q]]\nn = 1\n[q.s]\n[[q]]\n"
    );
    assert_eq!(
        renamed("[[p]]\n[p.s]\nx = 1\n", &["p", "0", "s"], "t"),
        "[[p]]\n[p.t]\nx = 1\n"
    );
    assert_eq!(
        renamed("t = { a.b = 1, c = 2 }\n", &["t", "a"], "'x'"),
        "t = { \"'x'\".b = 1, c = 2 }\n"
    );
    // The same key is left as it is written.
    let mut file = read("'a' = 1\n");
    file.rename(&["a"], "a").unwrap();
    assert_eq!(file.text(), "'a' = 1\n");
    let refused = |text: &str, path: &[&str], key: &str| {
        let mut file = read(text);
        let error = file.rename(path, key).unwrap_err();
        assert_eq!(file.text(), text);
        (
            error.kind(),
            error.at(),
            error.path().map(<[String]>::to_vec).unwrap_or_default(),
        )
    };
    assert_eq!(
        refused("a = 1\n[b]\n", &["a"], "b"),
        ("key_exists", Some(7), steps(&["b"]))
    );
    assert_eq!(
        refused("[t]\na = 1\nb = 2\n", &["t", "b"], "a"),
        ("key_exists", Some(4), steps(&["t", "a"]))
    );
    assert_eq!(
        refused("a = [1]\n", &["a", "0"], "b"),
        ("mismatch", Some(5), steps(&["a", "0"]))
    );
    assert_eq!(
        refused("[[p]]\n", &["p", "0"], "b"),
        ("mismatch", Some(2), steps(&["p", "0"]))
    );
}
