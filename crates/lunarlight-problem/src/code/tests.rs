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
            title: "The warehouse is closed",
            docs: "It opens at eight.",
            retired: "2.0",
        },
        EMPTY_CART = "CART-1" { status: 400, title: "The cart is empty", docs: "Add something." }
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
            title: "The order has already shipped",
            docs: "Return it instead.",
            index: "https://acme.example/errors",
            retired: None,
        }
    );
}

#[test]
fn every_code_is_listed_in_the_order_it_is_declared_the_retired_among_them() {
    let listed: Vec<_> = acme::CODES
        .iter()
        .map(|one| (one.code, one.status, one.retired))
        .collect();
    assert_eq!(
        listed,
        [
            ("ACME_E0001", 409, None),
            ("ACME_E0002", 503, Some("2.0")),
            ("CART-1", 400, None),
        ]
    );
    assert_eq!(acme::CODES.first(), Some(acme::ACME_E0001.declaration()));
    assert_eq!(acme::CODES.last(), Some(acme::EMPTY_CART.declaration()));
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
