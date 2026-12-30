use super::*;

/// A registry as a project declares one.
mod acme {
    const ERRORS: &str = "https://acme.example/errors";

    crate::codes! {
        index: ERRORS,
        ACME_E0001 = {
            status: 409,
            title: "The order has already shipped",
            docs: "Return it instead.",
        },
        ACME_E0002 = {
            status: 503,
            severity: Critical,
            exit: 4,
            title: "The warehouse is closed",
            docs: "It opens at eight.",
            retired: "2.0",
        },
        EMPTY_CART = "CART-1" { status: 400, severity: Advisory, title: "The cart is empty", docs: "Add something." },
        LATE = { status: 504, exit: 125, title: "Late", means: "It is on its way.", docs: "Wait." },
        TOLD = "ACME-5" {
            status: 409,
            title: "Shipped",
            title_id: "acme.shipped.title",
            docs: "Return it.",
            docs_id: "acme.shipped.docs",
        }
    }
}

#[test]
fn a_code_shows_as_it_is_spelled_and_carries_what_is_published_about_it() {
    assert_eq!(acme::ACME_E0001.as_str(), "ACME_E0001");
    assert_eq!(acme::ACME_E0001.to_string(), "ACME_E0001");
    assert_eq!(format!("{:?}", acme::EMPTY_CART), "Code(CART-1)");
    assert_eq!(
        *acme::ACME_E0001.declaration(),
        Declaration {
            code: "ACME_E0001",
            status: 409,
            severity: Severity::Error,
            exit: FAILURE,
            title: "The order has already shipped",
            title_id: None,
            docs: "Return it instead.",
            docs_id: None,
            means: None,
            index: "https://acme.example/errors",
            retired: None,
        }
    );
}

#[test]
fn every_code_is_listed_in_the_order_it_is_declared_the_retired_among_them() {
    let listed: Vec<_> = acme::CODES
        .iter()
        .map(|one| (one.code, one.status, one.severity, one.exit, one.retired))
        .collect();
    assert_eq!(
        listed,
        [
            ("ACME_E0001", 409, Severity::Error, 1, None),
            ("ACME_E0002", 503, Severity::Critical, 4, Some("2.0")),
            ("CART-1", 400, Severity::Advisory, 1, None),
            ("LATE", 504, Severity::Error, 125, None),
            ("ACME-5", 409, Severity::Error, 1, None),
        ]
    );
    assert_eq!(acme::CODES.first(), Some(acme::ACME_E0001.declaration()));
    assert_eq!(acme::CODES.last(), Some(acme::TOLD.declaration()));
}

#[test]
fn a_code_names_the_ids_its_title_and_its_docs_have_in_the_catalog() {
    let told = acme::TOLD.declaration();
    assert_eq!(
        (told.title_id, told.docs_id),
        (Some("acme.shipped.title"), Some("acme.shipped.docs"))
    );
    let untold = acme::ACME_E0001.declaration();
    assert_eq!((untold.title_id, untold.docs_id), (None, None));
}

#[test]
fn a_code_is_made_from_the_declaration_it_is_handed() {
    // The registry's codes are constants, so the one way they are made is
    // reached at run time only here.
    let made = std::hint::black_box(Code::declared)(acme::EMPTY_CART.declaration());
    assert_eq!(made, acme::EMPTY_CART);
    assert_ne!(made, acme::ACME_E0001);
}

#[test]
fn a_code_s_uri_is_its_place_in_the_index() {
    assert_eq!(
        acme::ACME_E0001.declaration().uri(),
        "https://acme.example/errors#acme_e0001"
    );
    assert_eq!(
        acme::EMPTY_CART.declaration().uri(),
        "https://acme.example/errors#cart-1"
    );
}

#[test]
fn a_code_that_explains_nothing_is_no_declaration() {
    assert!(explained("A-1_b", 400, "title", "docs"));
    assert!(explained("7", 599, "title", "docs"));
    for code in ["", " ", "A 1", "A#1", "é", "A-1 "] {
        assert!(!explained(code, 400, "title", "docs"), "{code:?}");
    }
    for status in [0, 200, 399, 600] {
        assert!(!explained("A", status, "title", "docs"), "{status}");
    }
    assert!(!explained("A", 400, " \n", "docs"));
    assert!(!explained("A", 400, "title", ""));
}

#[test]
fn a_code_exits_as_a_failure_that_a_shell_does_not_answer_for_itself() {
    assert!(exits_with(1));
    assert!(exits_with(125));
    for exit in [0, 126, 127, 128, 130, 255] {
        assert!(!exits_with(exit), "{exit}");
    }
}

#[test]
fn severity_is_named_the_same_everywhere_and_ordered_by_how_much_it_matters() {
    let all = [
        Severity::Advisory,
        Severity::Warning,
        Severity::Error,
        Severity::Critical,
    ];
    let named: Vec<String> = all.iter().map(ToString::to_string).collect();
    assert_eq!(named, ["advisory", "warning", "error", "critical"]);
    assert!(all.is_sorted());
    assert_eq!(Severity::default(), Severity::Error);
}

#[test]
fn a_code_means_what_it_is_declared_to_and_its_docs_where_it_says_nothing() {
    assert_eq!(acme::LATE.means(), "It is on its way.");
    assert_eq!(acme::ACME_E0001.means(), "Return it instead.");
    let listed = acme::CODES.iter().filter_map(|one| one.means);
    assert_eq!(listed.collect::<Vec<_>>(), ["It is on its way."]);
    for (means, something) in [
        (None, true),
        (Some("a"), true),
        (Some(""), false),
        (Some(" \n"), false),
    ] {
        assert_eq!(means_something(means), something, "{means:?}");
    }
}
