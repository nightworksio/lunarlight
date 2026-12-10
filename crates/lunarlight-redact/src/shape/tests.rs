use regex_automata::nfa::thompson::{NFA, State};
use regex_automata::util::{look::Look, primitives::StateID, syntax};

use super::*;
use crate::testing::{joined, pairs};

fn found(shape: &Shape, text: &str) -> Vec<String> {
    shape
        .found(text.as_bytes())
        .map(|range| text[range].to_owned())
        .collect()
}

fn standard(name: &str) -> Shape {
    Shape::standard()
        .unwrap()
        .into_iter()
        .find(|shape| shape.name() == name)
        .unwrap()
}

#[test]
fn the_first_group_is_what_is_removed() {
    let shape = Shape::new("pin", "pin=([0-9]+)").unwrap();
    assert_eq!(found(&shape, "pin=12 pin= pin=345"), ["12", "345"]);
}

#[test]
fn without_a_group_the_whole_match_is() {
    let shape = Shape::new("pin", "pin=[0-9]+").unwrap();
    assert_eq!(found(&shape, "a pin=12"), ["pin=12"]);
}

#[test]
fn a_group_that_took_no_part_leaves_the_whole_match() {
    let shape = Shape::new("pin", "pin=([0-9]+)|secret").unwrap();
    assert_eq!(found(&shape, "a secret pin=1"), ["secret", "1"]);
}

#[test]
fn nothing_is_not_something_to_remove() {
    let shape = Shape::new("none", "x*").unwrap();
    assert_eq!(found(&shape, "abxxc"), ["xx"]);
}

#[test]
fn a_proof_decides_by_what_would_be_removed() {
    let shape = Shape::new("id", "id [0-9a-z]+")
        .unwrap()
        .proven_by("[0-9]")
        .unwrap();
    assert_eq!(found(&shape, "id card id a1 id"), ["id a1"]);
}

#[test]
fn a_pattern_that_cannot_be_read_is_refused_by_name() {
    let refused = [
        Shape::new("ours", "(").unwrap_err(),
        Shape::new("ours", "a").unwrap().proven_by("[").unwrap_err(),
    ];
    for error in refused {
        assert!(
            matches!(&error, RuleError::Pattern { name, reason } if name == "ours" && reason.contains("unclosed")),
            "{error}"
        );
    }
}

#[test]
fn a_pattern_means_what_it_means_to_every_engine() {
    let found_by = |pattern: &str, text: &str| found(&Shape::new("x", pattern).unwrap(), text);
    assert_eq!(found_by(r"\<\w+\>", "a <b> c"), ["<b>"]);
    assert_eq!(found_by("é+", "aééa"), ["éé"]);
    assert_eq!(found_by(r"\v", "\n\x0b\x0c\r"), ["\x0b"]);
    assert_eq!(found_by(r"[!--]+", "a!,-.b"), ["!,-"]);
    assert_eq!(found_by(r"x(a)(b)", "xab"), ["a"]);
}

#[test]
fn a_pattern_other_engines_read_otherwise_is_refused() {
    for pattern in ["(?i)a", r"\b", "a**", "(?:a{900}){3}"] {
        assert!(
            matches!(Shape::new("ours", pattern), Err(RuleError::Pattern { .. })),
            "{pattern}"
        );
    }
}

#[test]
fn a_pattern_of_its_own_that_cannot_be_compiled_is_refused() {
    let refused = compiled("ours", "(").unwrap_err();
    assert!(
        matches!(&refused, RuleError::Pattern { name, .. } if name == "ours"),
        "{refused}"
    );
}

#[test]
fn what_is_random_is_told_from_what_is_a_word() {
    let scheme = standard("scheme");
    for word in [
        "Basic subscription",
        "Basic JavaScript",
        "bearer certificates",
        "Basic 2026-2027",
        "Basic a1b2c3d",
    ] {
        assert!(found(&scheme, word).is_empty(), "{word}");
    }
    for value in ["a1b2c3d4", "dXNlcjpwYXNz", "abcdefg1", "1abcdefg"] {
        assert_eq!(found(&scheme, &format!("bearer {value}")), [value]);
    }
}

#[test]
fn a_login_goes_up_to_the_last_at_sign_of_the_authority() {
    let login = standard("login");
    let cases = [
        ("db://app:pa@ss@host/x@y", vec!["app:pa@ss"]),
        ("db://:pass@host", vec![":pass"]),
        ("http://host:8080/me@x", vec![]),
        ("http://host:8080?me@x", vec![]),
        ("http://host:8080#me@x", vec![]),
        ("ssh://git@host:22/x", vec![]),
        (r#"["http://host:80","me@x"]"#, vec![]),
    ];
    for (text, logins) in cases {
        assert_eq!(found(&login, text), logins, "{text}");
    }
}

/// An encrypted JWT is taken whole, its five parts, with its encrypted key
/// empty where the key was agreed beforehand; an empty part elsewhere, or a
/// part too few, is no token.
#[test]
fn an_encrypted_jwt_is_taken_by_its_five_parts() {
    let jwt = standard("jwt");
    let header = joined("ey<>JhbGciOiJkaXIiLCJlbmMiOiJBMjU2R0NNIn0");
    let direct = format!("{header}..aXYtb2YtdHdlbHZl.Y2lwaGVy.dGFn");
    let wrapped = format!("{header}.ZW5jcnlwdGVkLWtleQ.aXYtb2YtdHdlbHZl.Y2lwaGVy.dGFn");
    assert_eq!(found(&jwt, &format!("refused {direct}.")), [direct]);
    assert_eq!(found(&jwt, &format!("\"{wrapped}\"")), [wrapped]);
    for near in [
        format!("{header}..aXYtb2YtdHdlbHZl.Y2lwaGVy"),
        format!("{header}.a2V5..Y2lwaGVy.dGFn"),
        format!("{header}..aXY.Y2lwaGVy."),
    ] {
        assert_eq!(found(&jwt, &near), Vec::<String>::new(), "{near}");
    }
}

#[test]
fn a_shape_stops_where_its_value_does() {
    let aws = standard("aws");
    let id = joined("AK<>IAABCDEFGHIJKLMNO2");
    assert_eq!(found(&aws, &format!("id={id};")), [id]);
    assert_eq!(
        found(&aws, "SLOVAKIAHANDELSMAATSCHAPPIJ 2"),
        Vec::<String>::new()
    );
}

/// How far a search for `pattern` looks from `at`, and where what it finds ends.
///
/// The search `regex` does, one byte at a time: every way the pattern can still
/// match is a thread, the ones before are preferred, and it stops where none is
/// left.
fn search(nfa: &NFA, text: &[u8], at: usize) -> (usize, Option<usize>) {
    let mut threads = Vec::new();
    let mut found = None;
    for now in at..=text.len() {
        if found.is_none() {
            follow(nfa, text, now, nfa.start_anchored(), &mut threads);
        }
        let mut next = Vec::new();
        for id in threads {
            let to = match nfa.state(id) {
                State::Match { .. } => {
                    found = Some(now);
                    break;
                }
                State::ByteRange { trans } => trans.matches(text, now).then_some(trans.next),
                State::Sparse(sparse) => sparse.matches(text, now),
                State::Dense(dense) => dense.matches(text, now),
                _ => None,
            };
            if let Some(to) = to {
                follow(nfa, text, now.saturating_add(1), to, &mut next);
            }
        }
        threads = next;
        if found.is_some() && threads.is_empty() {
            return (now.saturating_sub(at), found);
        }
    }
    (text.len().saturating_sub(at), found)
}

/// Adds where a thread at `id` can read a byte.
fn follow(nfa: &NFA, text: &[u8], at: usize, id: StateID, threads: &mut Vec<StateID>) {
    if threads.contains(&id) {
        return;
    }
    threads.push(id);
    match nfa.state(id) {
        State::Union { alternates } => {
            for id in alternates {
                follow(nfa, text, at, *id, threads);
            }
        }
        State::BinaryUnion { alt1, alt2 } => {
            follow(nfa, text, at, *alt1, threads);
            follow(nfa, text, at, *alt2, threads);
        }
        State::Capture { next, .. } => follow(nfa, text, at, *next, threads),
        State::Look { look, next } => {
            let holds = match look {
                Look::Start => at == 0,
                _ => at == text.len(),
            };
            if holds {
                follow(nfa, text, at, *next, threads);
            }
        }
        _ => {}
    }
}

#[test]
fn no_shape_that_ships_looks_much_further_than_it_removes() {
    let ascii = syntax::Config::new().unicode(false).utf8(false);
    let patterns = SHAPES
        .iter()
        .flat_map(|(_, pattern, proof)| [Some(*pattern), *proof])
        .flatten();
    for pattern in patterns {
        let nfa = NFA::compiler()
            .syntax(ascii)
            .configure(NFA::config().utf8(false))
            .build(pattern)
            .unwrap();
        let found_in = compiled("", pattern).unwrap();
        for part in pairs() {
            let text = part.repeat(300_usize.div_ceil(part.len()));
            // One search that finds nothing is linear whatever it looks for.
            if !found_in.is_match(part.repeat(4).as_bytes()) {
                continue;
            }
            let (mut at, mut looked) = (0, 0);
            while let (far, Some(end)) = search(&nfa, text.as_bytes(), at) {
                looked += far;
                at = end.max(at + 1);
            }
            assert!(looked < 3 * text.len(), "{pattern} {part:?} {looked}");
        }
    }
}

/// Where a search for `nfa` that starts at `at` and goes back to try another way
/// wherever one is left, as PCRE and JavaScript do, finds its end. Every state it
/// enters is counted in `steps`, and it gives up past `most`.
fn back(
    nfa: &NFA,
    text: &[u8],
    id: StateID,
    at: usize,
    steps: &mut usize,
    most: usize,
) -> Option<usize> {
    *steps = (*steps).saturating_add(1);
    if *steps > most {
        return None;
    }
    let mut go = |id, at| back(nfa, text, id, at, steps, most);
    match nfa.state(id) {
        State::Match { .. } => Some(at),
        State::ByteRange { trans } => trans
            .matches(text, at)
            .then(|| go(trans.next, at.saturating_add(1)))
            .flatten(),
        State::Sparse(sparse) => sparse
            .matches(text, at)
            .and_then(|next| go(next, at.saturating_add(1))),
        State::Dense(dense) => dense
            .matches(text, at)
            .and_then(|next| go(next, at.saturating_add(1))),
        State::Union { alternates } => alternates.iter().find_map(|id| go(*id, at)),
        State::BinaryUnion { alt1, alt2 } => go(*alt1, at).or_else(|| go(*alt2, at)),
        State::Capture { next, .. } => go(*next, at),
        State::Look { look, next } => {
            let holds = match look {
                Look::Start => at == 0,
                _ => at == text.len(),
            };
            holds.then(|| go(*next, at)).flatten()
        }
        State::Fail => None,
    }
}

/// PCRE and JavaScript have neither the machine `regex` searches with nor a way
/// to keep from going back, and the PHP and TypeScript twins search with them.
#[test]
fn no_pattern_that_ships_goes_back_further_than_a_line_is_long() {
    let ascii = syntax::Config::new().unicode(false).utf8(false);
    let patterns = SHAPES
        .iter()
        .flat_map(|(_, pattern, proof)| [Some(*pattern), *proof])
        .chain([Some(RANDOM), Some(block::WITHIN)])
        .flatten();
    for pattern in patterns {
        let nfa = NFA::compiler()
            .syntax(ascii)
            .configure(NFA::config().utf8(false))
            .build(pattern)
            .unwrap();
        for part in pairs() {
            let text = part.repeat(240_usize.div_ceil(part.len()));
            let text = text.as_bytes();
            let most = 12 * text.len();
            let (mut at, mut steps) = (0, 0);
            while at <= text.len() && steps <= most {
                match back(&nfa, text, nfa.start_anchored(), at, &mut steps, most) {
                    Some(end) => at = end.max(at + 1),
                    None => at += 1,
                }
            }
            assert!(steps <= most, "{pattern} {part:?}");
        }
    }
}
