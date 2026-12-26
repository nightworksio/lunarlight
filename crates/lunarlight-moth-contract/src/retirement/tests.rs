use std::time::{Duration, SystemTime};

use lunarlight_json::{Options, parse};
use lunarlight_moth::{App, Group};

use super::*;
use crate::app::AppContract;
use crate::contract::Contract;
use crate::diff::{Diff, diff, diff_on};
use crate::error::Kind;
use crate::operation::Operation;

/// Deprecated in June 2026, and gone on `sunset`.
fn going(sunset: Option<&str>) -> Retirement {
    Retirement::read("2026-06-30T00:00:00Z", sunset).unwrap()
}

/// The day the tests' route goes, and its instant.
const DAY: &str = "2027-06-30T00:00:00Z";
const SECONDS: u64 = 1_814_313_600;

/// The contract of one operation, going as `retirement` says.
fn contract(retirement: Option<Retirement>) -> Contract {
    let operation = Operation::delete("forgetNote", "/v1/notes/{id}");
    let operation = match retirement {
        Some(retirement) => operation.retired(retirement),
        None => operation,
    };
    Contract::new().with(operation).unwrap()
}

/// Everything a retirement says.
fn whole() -> Retirement {
    let going = going(Some(DAY)).followed_by("/v2/notes").unwrap();
    going.explained_at("https://notes.example/changes").unwrap()
}

#[test]
fn a_document_names_a_route_that_is_going_deprecated_with_its_day_and_is_read_back() {
    let plain = contract(None).openapi("Notes", "1.0.0");
    assert!(!plain.contains("deprecated"), "{plain}");
    assert!(!plain.contains(RETIREMENT), "{plain}");
    for retirement in [whole(), going(None)] {
        let contract = contract(Some(retirement));
        let document = contract.openapi("Notes", "1.0.0");
        assert_eq!(Contract::read(&document), Ok(contract));
    }
    let written = contract(Some(whole())).openapi("Notes", "1.0.0");
    let written: String = written.split_whitespace().collect();
    let says = concat!(
        r#""deprecated":true,"x-retirement":{"since":"2026-06-30T00:00:00Z","#,
        r#""sunset":"2027-06-30T00:00:00Z","successor":"/v2/notes","#,
        r#""documentation":"https://notes.example/changes"}"#
    );
    assert!(written.contains(says), "{written}");
}

#[test]
fn a_retirement_that_says_none_is_not_read() {
    for text in [
        "7",
        "{}",
        r#"{"since": 7}"#,
        r#"{"since": "soon"}"#,
        r#"{"since": "2026-06-30T00:00:00Z", "sunset": 7}"#,
        r#"{"since": "2026-06-30T00:00:00Z", "sunset": "2026-06-29T00:00:00Z"}"#,
        r#"{"since": "2026-06-30T00:00:00Z", "successor": 7}"#,
        r#"{"since": "2026-06-30T00:00:00Z", "successor": "/a>"}"#,
        r#"{"since": "2026-06-30T00:00:00Z", "documentation": 7}"#,
        r#"{"since": "2026-06-30T00:00:00Z", "documentation": ""}"#,
    ] {
        let document = parse(text, &Options::new()).unwrap();
        assert_eq!(read(document.root()), None, "{text}");
    }
    let document = contract(Some(whole())).openapi("Notes", "1.0.0");
    let broken = document.replace("2026-06-30T00:00:00Z", "soon");
    let error = Contract::read(&broken).unwrap_err();
    assert_eq!(error.reason(), Kind::Unread);
    assert_eq!(error.at(), "/paths/~1v1~1notes~1{id}/delete/x-retirement");
}

#[test]
fn a_document_of_any_writer_keeps_a_retirement_and_lists_a_deprecated_with_no_day() {
    let written = contract(Some(whole()));
    let document = written.openapi("Notes", "1.0.0");
    let (read, skipped) = Contract::read_any(&document).unwrap();
    assert_eq!(read.operations()[0].retirement(), Some(&whole()));
    let named = |skipped: &[crate::Skipped]| -> Vec<String> {
        let places = skipped.iter().map(|skipped| skipped.at().to_owned());
        places.filter(|at| at.contains("/delete/")).collect()
    };
    assert_eq!(named(&skipped), Vec::<String>::new());
    let broken = document.replace("2026-06-30T00:00:00Z", "soon");
    let (read, skipped) = Contract::read_any(&broken).unwrap();
    assert_eq!(read.operations()[0].retirement(), None);
    assert_eq!(
        named(&skipped),
        [
            "/paths/~1v1~1notes~1{id}/delete/deprecated",
            "/paths/~1v1~1notes~1{id}/delete/x-retirement",
        ]
    );
}

/// The instant `offset` seconds after the tests' day, or before it.
fn at(offset: i64) -> SystemTime {
    let seconds = SECONDS.saturating_add_signed(offset);
    SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_secs(seconds))
        .unwrap()
}

/// Each change of `diff`, by its name and whether it breaks.
fn changes(diff: &Diff) -> Vec<(&'static str, bool)> {
    let differences = diff.differences().iter();
    differences
        .map(|difference| (difference.change.name(), difference.breaks))
        .collect()
}

#[test]
fn a_route_is_taken_out_on_its_day_and_no_sooner() {
    let after = Contract::new();
    let released = contract(Some(going(Some(DAY))));
    assert_eq!(changes(&diff(&released, &after)), [("removed", true)]);
    for (offset, breaks) in [(-1, true), (0, false), (1, false)] {
        let found = diff_on(&released, &after, at(offset));
        assert_eq!(changes(&found), [("removed", breaks)], "{offset}");
        assert_eq!(found.holds().is_err(), breaks, "{offset}");
    }
    for kept in [contract(None), contract(Some(going(None)))] {
        let found = diff_on(&kept, &after, at(1));
        assert_eq!(changes(&found), [("removed", true)]);
    }
}

#[test]
fn a_retirement_that_comes_goes_or_moves_breaks_none_but_an_earlier_day() {
    let of = |sunset| contract(Some(going(sunset)));
    let sooner = Some("2027-06-29T23:59:59Z");
    let later = Some("2027-07-01T00:00:00Z");
    for (before, after, change) in [
        (contract(None), of(Some(DAY)), ("retired", false)),
        (of(Some(DAY)), contract(None), ("kept", false)),
        (of(None), of(Some(DAY)), ("retirement_changed", false)),
        (of(Some(DAY)), of(None), ("retirement_changed", false)),
        (of(Some(DAY)), of(later), ("retirement_changed", false)),
        (of(Some(DAY)), of(sooner), ("retirement_changed", true)),
        (
            of(Some(DAY)),
            contract(Some(whole())),
            ("retirement_changed", false),
        ),
    ] {
        let found = diff(&before, &after);
        assert_eq!(changes(&found), [change]);
        assert_eq!(found.differences()[0].at, "DELETE /v1/notes/{id}");
    }
    assert_eq!(changes(&diff(&of(None), &of(None))).len(), 0);
}

#[test]
fn an_application_s_operation_goes_as_its_route_says() {
    let app = || {
        App::new(())
            .get("/kept", || async { "{}" })
            .unwrap()
            .group(Group::new("/v1").retired(whole()), |app| {
                app.get("/notes", || async { "{}" })
            })
            .unwrap()
    };
    let notes = || Operation::get("list notes", "/v1/notes");
    for operation in [notes(), notes().retired(whole())] {
        let app = app().describe(operation).unwrap();
        let said = app.contract().unwrap().operations()[0].retirement();
        assert_eq!(said, Some(&whole()));
    }
    let kept = || Operation::get("keep", "/kept");
    let described = app().describe(kept()).unwrap();
    let said = described.contract().unwrap().operations()[0].retirement();
    assert_eq!(said, None);
    for (operation, at) in [
        (notes().retired(going(None)), "GET /v1/notes"),
        (kept().retired(whole()), "GET /kept"),
    ] {
        let error = app().describe(operation).err().unwrap();
        assert_eq!(error.reason(), Kind::Retirement);
        assert_eq!(error.at(), at);
    }
}
