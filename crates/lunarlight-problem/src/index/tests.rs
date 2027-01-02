use serde_json::error::Category;

use super::*;

mod acme {
    crate::codes! {
        index: "https://acme.example/errors",
        ACME_E10 = { status: 503, severity: Warning, exit: 3, title: "Ten", means: "It is ten.", docs: "Docs ten." },
        ACME_E9 = { status: 409, title: "Nine", docs: "Docs nine.\n", retired: "2.0" },
        FIRST = "ABLE-1" { status: 400, title: "One", docs: "Docs \"one\"." }
    }
}

const FILE: &str = r#"{
  "version": 1,
  "codes": [
    {"code":"ABLE-1","type":"https://acme.example/errors#able-1","status":400,"title":"One","docs":"Docs \"one\"."},
    {"code":"ACME_E9","type":"https://acme.example/errors#acme_e9","status":409,"title":"Nine","docs":"Docs nine.\n","retired":"2.0"},
    {"code":"ACME_E10","type":"https://acme.example/errors#acme_e10","status":503,"severity":"warning","exit":3,"title":"Ten","docs":"Docs ten.","means":"It is ten."}
  ]
}
"#;

const PAGE: &str = r#"# Errors

Every error code there is or has been. A code is never given to another
problem, so it is the thing to search for.

## `ABLE-1`

**One** (HTTP 400)

Docs "one".

## `ACME_E9`

**Nine** (HTTP 409)

Docs nine.

Retired in 2.0: nothing raises it any more.

## `ACME_E10`

**Ten** (HTTP 503, warning, exit 3)

It is ten.

Docs ten.
"#;

fn index() -> Index {
    Index::of(acme::CODES)
}

/// The index with its last code, `ACME_E10`, changed by `change`.
fn changed(change: impl FnOnce(&mut Entry)) -> Index {
    let mut index = index();
    change(index.codes.last_mut().unwrap());
    index
}

fn refused(now: Index, published: &Index) -> Vec<Refusal> {
    let refused = now.after(published).unwrap_err();
    assert_eq!(refused.kind(), "index_refused");
    assert_eq!(Some(refused.reason()), refused.refusals().first());
    refused.refusals().to_vec()
}

fn ten() -> String {
    "ACME_E10".to_owned()
}

#[test]
fn an_index_is_written_a_code_to_a_line_by_family_and_number_and_read_back() {
    assert_eq!(index().to_string(), FILE);
    assert_eq!(Index::read(FILE).unwrap(), index());
    let empty = Index::default();
    assert_eq!(Index::read(&empty.to_string()).unwrap(), empty);
}

#[test]
fn a_code_s_ids_in_the_catalog_are_published_and_read_back() {
    mod told {
        crate::codes! {
            index: "https://acme.example/errors",
            TOLD = "ACME-5" {
                status: 409,
                title: "Shipped",
                title_id: "acme.shipped.title",
                docs: "Return it.",
                docs_id: "acme.shipped.docs",
            },
        }
    }
    let index = Index::of(told::CODES);
    let line = r#"{"code":"ACME-5","type":"https://acme.example/errors#acme-5","status":409,"title":"Shipped","title_id":"acme.shipped.title","docs":"Return it.","docs_id":"acme.shipped.docs"}"#;
    assert_eq!(
        index.to_string(),
        format!("{{\n  \"version\": 1,\n  \"codes\": [\n    {line}\n  ]\n}}\n")
    );
    assert_eq!(Index::read(&index.to_string()).unwrap(), index);
    // The page is the English, whatever the ids.
    assert!(!index.page().contains("acme.shipped"));
    assert_eq!(index.after(&Index::default()), Ok(Index::of(told::CODES)));
}

#[test]
fn a_page_has_a_heading_for_each_code_the_retired_among_them() {
    assert_eq!(index().page(), PAGE);
}

#[test]
fn a_file_that_is_not_an_index_of_this_version_is_not_read() {
    let other = FILE.replace("\"version\": 1", "\"version\": 2");
    let said = Index::read(&other).unwrap_err().to_string();
    assert!(
        said.starts_with("an index of version 2 is not read here, only version 1"),
        "{said}"
    );
    // Each is refused for what it holds, where it holds it, and not as text
    // that is no JSON.
    let refused = |text: &str| {
        let error = Index::read(text).unwrap_err();
        (error.classify(), error.to_string())
    };
    assert_eq!(
        refused("{}"),
        (
            Category::Data,
            "missing field `version` at line 1 column 2".to_owned()
        )
    );
    assert_eq!(
        refused(&FILE.replace("docs", "doc")),
        (
            Category::Data,
            "unknown field `doc`, expected one of `code`, `type`, `status`, `severity`, `exit`, `title`, `title_id`, `docs`, `docs_id`, `means`, `retired` at line 4 column 97".to_owned()
        )
    );
}

#[test]
fn an_index_follows_the_first_one_its_own_and_one_with_fewer_codes() {
    assert_eq!(index().after(&Index::default()), Ok(index()));
    assert_eq!(index().after(&index()), Ok(index()));
    let mut fewer = index();
    fewer.codes.remove(0);
    assert_eq!(index().after(&fewer), Ok(index()));
    assert_eq!(index().codes().len(), 3);
}

#[test]
fn a_published_code_is_never_removed() {
    let mut fewer = index();
    fewer.codes.pop();
    assert_eq!(refused(fewer, &index()), [Refusal::Removed(ten())]);
}

#[test]
fn a_code_is_retired_for_good() {
    let retired = || changed(|entry| entry.retired = Some("3.0".to_owned()));
    assert_eq!(retired().after(&index()), Ok(retired()));
    assert_eq!(retired().after(&retired()), Ok(retired()));
    assert_eq!(refused(index(), &retired()), [Refusal::Revived(ten())]);
}

#[test]
fn a_code_is_reworded_one_part_at_a_time_and_never_given_to_another_problem() {
    let titled = || changed(|entry| entry.title = "Another".to_owned());
    let explained = || changed(|entry| entry.docs = "Other docs.".to_owned());
    let both = changed(|entry| {
        entry.title = "Another".to_owned();
        entry.docs = "Other docs.".to_owned();
    });
    assert_eq!(titled().after(&index()), Ok(titled()));
    assert_eq!(explained().after(&index()), Ok(explained()));
    assert_eq!(refused(both, &index()), [Refusal::Reused(ten())]);
}

#[test]
fn a_published_code_keeps_its_type_and_its_status() {
    let moved = || changed(|entry| entry.uri = "https://errors.example/acme#acme_e10".to_owned());
    assert_eq!(refused(moved(), &index()), [Refusal::Moved(ten())]);
    assert_eq!(moved().after(&Index::default()), Ok(moved()));
    let recast = || changed(|entry| entry.status = 500);
    assert_eq!(refused(recast(), &index()), [Refusal::Recast(ten())]);
    assert_eq!(recast().after(&recast()), Ok(recast()));
    // Every way it may not is said, in one go.
    let retired = changed(|entry| entry.retired = Some("3.0".to_owned()));
    let all = changed(|entry| {
        entry.uri = "https://errors.example/acme#acme_e10".to_owned();
        entry.status = 500;
        entry.title = "Another".to_owned();
        entry.docs = "Other docs.".to_owned();
    });
    assert_eq!(
        refused(all, &retired),
        [
            Refusal::Revived(ten()),
            Refusal::Moved(ten()),
            Refusal::Recast(ten()),
            Refusal::Reused(ten()),
        ]
    );
}

#[test]
fn a_type_that_does_not_point_at_the_heading_of_its_code_is_refused() {
    for uri in [
        "https://acme.example/errors#acme_e9",
        "https://acme.example/errors#ACME_E10",
        "https://acme.example/errors/acme_e10",
        "acme_e10",
        "",
    ] {
        let misplaced = changed(|entry| entry.uri = uri.to_owned());
        assert_eq!(
            refused(misplaced, &Index::default()),
            [Refusal::Misplaced(ten())],
            "{uri}"
        );
    }
    let anchored = changed(|entry| entry.uri = "#acme_e10".to_owned());
    assert_eq!(anchored.clone().after(&Index::default()), Ok(anchored));
}

#[test]
fn a_code_declared_twice_is_refused_whatever_its_case() {
    let twice = Index::of(&[acme::CODES, acme::CODES].concat());
    assert_eq!(
        refused(twice, &Index::default()),
        ["ABLE-1", "ACME_E9", "ACME_E10"].map(|code| Refusal::Twice(code.to_owned()))
    );
    let mut cased = index();
    let mut same = cased.codes.first().unwrap().clone();
    same.code = "able-1".to_owned();
    cased.codes.push(same);
    assert_eq!(
        refused(cased, &Index::default()),
        [Refusal::Twice("able-1".to_owned())]
    );
}

#[test]
fn a_code_that_explains_nothing_is_refused() {
    let blank = changed(|entry| entry.docs = " ".to_owned());
    assert_eq!(
        refused(blank, &Index::default()),
        [Refusal::Unexplained(ten())]
    );
    for exit in [0, 126, 255] {
        let signalled = changed(|entry| entry.exit = Some(exit));
        assert_eq!(
            refused(signalled, &Index::default()),
            [Refusal::Unexplained(ten())],
            "{exit}"
        );
    }
}

#[test]
fn nothing_refused_is_no_refusal() {
    assert_eq!(IndexError::of(Vec::new()), None);
}

#[test]
fn every_refusal_says_what_to_do_on_a_line_of_its_own() {
    let code = || "A-1".to_owned();
    let refused = IndexError::of(vec![
        Refusal::Removed(code()),
        Refusal::Revived(code()),
        Refusal::Reused(code()),
        Refusal::Twice(code()),
        Refusal::Unexplained(code()),
        Refusal::Moved(code()),
        Refusal::Recast(code()),
        Refusal::Misplaced(code()),
    ])
    .unwrap();
    assert_eq!(refused.reason(), &Refusal::Removed(code()));
    assert_eq!(
        refused.to_string(),
        "A-1 was published and is gone; declare it again, and say when it was retired\n\
         A-1 was retired and is raised again; give the problem a code of its own\n\
         A-1 has another title and other docs than were published; give a new problem a code of its own, or reword one at a time\n\
         A-1 is declared more than once; give each problem a code of its own\n\
         \"A-1\" explains nothing; a code is letters, digits, - and _, its status is from 400 to 599, its exit code from 1 to 125, and its title and docs are not blank\n\
         A-1 has another type than was published; keep the index where it was published, or give the problem a code of its own\n\
         A-1 is answered with another HTTP status than was published; give the problem a code of its own\n\
         the type of \"A-1\" does not end in # and the code in lower case, where its heading is on the page"
    );
}

/// What the filter ends with, and what it wrote, given `input`.
fn filtered(input: &str) -> (u8, String, String) {
    let (mut out, mut errors) = (Vec::new(), Vec::new());
    let ended = filter(&mut input.as_bytes(), &mut out, &mut errors);
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (ended, text(out), text(errors))
}

#[test]
fn the_filter_writes_the_page_of_an_index_that_follows_the_published_one() {
    let page = (0, PAGE.to_owned(), String::new());
    assert_eq!(filtered(FILE), page);
    assert_eq!(filtered(&FILE.repeat(2)), page);
    // A registry written elsewhere need not be in order.
    let mut unordered = index();
    unordered.codes.reverse();
    assert_eq!(filtered(&unordered.to_string()), page);
}

#[test]
fn the_filter_writes_no_page_of_an_index_that_is_refused() {
    let declared = Index::of(&[]);
    let (ended, out, errors) = filtered(&format!("{declared}{FILE}"));
    assert_eq!((ended, out.as_str()), (1, ""));
    assert_eq!(errors.lines().count(), 3);
    assert!(errors.starts_with("ABLE-1 was published and is gone"));
}

#[test]
fn the_filter_says_how_it_is_used_where_it_reads_no_index_or_too_many() {
    let used = |said: &str| (2, String::new(), format!("{said}\n{USAGE}\n"));
    let counted = used("one index or two are read, and no more");
    assert_eq!(filtered(""), counted);
    assert_eq!(filtered(&FILE.repeat(3)), counted);
    let (ended, out, errors) = filtered("not json");
    assert_eq!((ended, out.as_str()), (2, ""));
    assert!(errors.ends_with(&format!("{USAGE}\n")), "{errors}");
    let (mut out, mut errors) = (Vec::new(), Vec::new());
    assert_eq!(filter(&mut &b"\xff"[..], &mut out, &mut errors), 2);
}

#[test]
fn the_filter_fails_where_the_page_cannot_be_written() {
    let mut full: &mut [u8] = &mut [];
    let mut errors = Vec::new();
    assert_eq!(filter(&mut FILE.as_bytes(), &mut full, &mut errors), 1);
    assert_eq!(errors, b"");
}

#[test]
fn a_code_that_is_said_to_mean_nothing_is_refused() {
    let blank = changed(|entry| entry.means = Some(" ".to_owned()));
    let refused = blank.after(&Index::default()).unwrap_err();
    assert_eq!(
        refused.refusals(),
        [Refusal::Unexplained("ACME_E10".to_owned())]
    );
    let silent = changed(|entry| entry.means = None);
    assert!(silent.after(&index()).is_ok());
}
