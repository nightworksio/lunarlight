use super::*;

/// The places of `count` pointers, each named for `type`.
fn of(count: usize) -> Places {
    let mut places = Places::default();
    for at in 0..count {
        places.add(&format!("/{at}"), "type");
    }
    places
}

#[test]
fn as_many_places_are_named_as_fit_and_one_more_cuts_them() {
    assert!(of(0).is_empty());
    let one = of(1);
    assert!(!one.is_empty());
    assert_eq!((one.named(), one.is_cut()), (1, false));
    let most = of(MOST_PLACES);
    assert_eq!((most.named(), most.is_cut()), (MOST_PLACES, false));
    let more = of(MOST_PLACES.saturating_add(1));
    assert_eq!((more.named(), more.is_cut()), (MOST_PLACES, true));
}

#[test]
fn a_place_that_does_not_fit_ends_the_places() {
    let mut places = Places::default();
    // `{"pointer":"…","reason":"type"}` is 30 bytes and the pointer's, with
    // one after it.
    let fits = MOST_PLACES_BYTES.saturating_sub(32);
    places.add(&"a".repeat(fits.saturating_add(1)), "type");
    places.add("/a", "type");
    assert_eq!((places.named(), places.is_cut()), (0, true));
    assert!(!places.is_empty(), "a place left out is one");
    let mut places = Places::default();
    places.add(&"a".repeat(fits), "type");
    assert_eq!((places.named(), places.is_cut()), (1, false));
}

#[test]
fn a_refusal_says_whether_a_schema_or_a_rule_is_not_met() {
    let schema = of(1).refusal(By::Schema);
    let rules = of(1).refusal(By::Rules);
    for refusal in [&schema, &rules] {
        assert_eq!(refusal.kind(), INVALID);
        assert_eq!(refusal.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
    let of_rule = |refusal: &FeatureRefusal| refusal.refused::<Invalid>().map(Invalid::is_ruled);
    assert_eq!(of_rule(&schema), Some(false));
    assert_eq!(of_rule(&rules), Some(true));
    assert_eq!(
        schema.explanation(),
        [
            "The request's body is not of the type the route reads.",
            "Nothing was done: the body was refused before the route read it.",
            "Mend each place the answer names in `errors`, by the keyword it does not meet, and send the request again.",
        ]
    );
    assert_eq!(
        rules.explanation(),
        [
            "The request's body breaks a rule of the route.",
            "Nothing was done with the body.",
            "Mend each place the answer names in `errors`, by the rule it breaks, and send the request again.",
        ]
    );
}

#[test]
fn places_said_to_be_cut_are() {
    let mut places = of(1);
    places.cut();
    assert_eq!((places.named(), places.is_cut()), (1, true));
}
