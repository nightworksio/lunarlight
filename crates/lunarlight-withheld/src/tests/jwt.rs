//! A JWT is withheld by its shape, signed or encrypted.

use super::*;

#[test]
fn a_bare_jwt_is_withheld_by_its_shape() {
    let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ4In0.c2lnbmF0dXJl";
    assert_eq!(
        withheld(&format!("the token {jwt} has expired")),
        "the token [REDACTED] has expired"
    );
    assert_eq!(withheld(&format!("({jwt}),")), "([REDACTED]),");
    assert_eq!(withheld(&format!("\"{jwt}\"")), "\"[REDACTED]\"");
    assert_eq!(withheld(&format!("refused {jwt}.")), "refused [REDACTED].");
    // Unsigned, after an escape, and two glued by what is no part of either.
    assert_eq!(withheld("eyJhbGciOiJub25lIn0.eyJ4IjoxfQ."), "[REDACTED]");
    assert_eq!(withheld(&format!("a\\n{jwt}")), "a\\n[REDACTED]");
    assert_eq!(withheld(&format!("{jwt}/{jwt}")), "[REDACTED]/[REDACTED]");
    // What only starts like one, or runs on from a word, is prose.
    for kept in [
        "eyJhbGci",
        "eyJhbGciOiIifQ.eyJi",
        "eyJhbGciOiIif.eyJ4.c2ln",
        "eyJhbGciOiIifQ.xyz.abc",
        "keyJhbGciOiIifQ.eyJi.c",
        "a.eyJi.c",
    ] {
        assert_eq!(withheld(kept), kept, "{kept}");
    }
}

/// An encrypted JWT is a header and four parts, the encrypted key empty where
/// the key was agreed beforehand; fewer parts, or an empty one but the key, are
/// prose.
#[test]
fn an_encrypted_jwt_is_withheld_by_its_five_parts() {
    let direct = "eyJhbGciOiJkaXIiLCJlbmMiOiJBMjU2R0NNIn0..aXYtb2YtdHdlbHZl.Y2lwaGVy.dGFn";
    assert_eq!(
        withheld(&format!("the token {direct} has expired")),
        "the token [REDACTED] has expired"
    );
    let wrapped = "eyJhbGciOiJSU0EtT0FFUCJ9.a2V5.aXY.Y2lwaGVy.dGFn";
    assert_eq!(withheld(&format!("({wrapped}),")), "([REDACTED]),");
    for kept in [
        "eyJhbGciOiIifQ..iv.ct",
        "eyJhbGciOiIifQ.key.iv.ct.",
        "eyJhbGciOiIifQ.key..ct.tag",
        "eyJhbGciOiIifQ...ct.tag",
    ] {
        assert_eq!(withheld(kept), kept, "{kept}");
    }
}

#[test]
fn a_long_run_of_what_starts_a_jwt_is_read_once() {
    let run = "eyJ".repeat(200_000);
    assert_eq!(withheld(&run), run);
    assert_eq!(withheld(&format!("{run}.eyJ.x")), "[REDACTED]");
}
