//! A Mastodon status that landed under an id of another shape.

use lunarlight_testkit::exchange::response as answer;

use super::*;

/// What `target` reads of an answer whose `id` is the JSON `id`: the id, and
/// the unusual one.
fn ids(target: &Target, id: &str) -> [Option<String>; 2] {
    let posted = target
        .read(&answer(200, &[], format!(r#"{{"id":{id}}}"#)))
        .unwrap();
    [posted.id(), posted.unusual_id()].map(|id| id.map(ToOwned::to_owned))
}

#[test]
fn a_status_id_of_another_shape_is_told_apart_as_the_server_gave_it() {
    let [.., discord_hook, _, _, _, mastodon] = targets();
    let given = |id: &str| ids(&mastodon, id);
    assert_eq!(given(r#""9x-Y_1""#), [Some("9x-Y_1".to_owned()), None]);
    for (id, unusual) in [
        (r#""a/../b""#, "a/../b"),
        (r#""..""#, ".."),
        (r#"" 1""#, " 1"),
        (r#""a\n\u202eb""#, "a\n\u{202e}b"),
        ("1234", "1234"),
    ] {
        assert_eq!(given(id), [None, Some(unusual.to_owned())], "{id}");
    }
    for none in ["null", "true", r#""""#, "[1]", r#"{"id":"1"}"#] {
        assert_eq!(given(none), [None, None], "{none}");
    }
    // Another vendor's id of another shape is not kept at all.
    assert_eq!(ids(&discord_hook, r#""a/b""#), [None, None]);
}

#[test]
fn an_unusual_id_is_kept_up_to_the_longest_id_and_names_nothing_to_delete() {
    let [.., mastodon] = targets();
    let long = "!".repeat(MOST_ID_BYTES);
    let quoted = |id: &str| format!(r#""{id}""#);
    assert_eq!(ids(&mastodon, &quoted(&long)), [None, Some(long.clone())]);
    assert_eq!(ids(&mastodon, &quoted(&format!("{long}!"))), [None, None]);

    let posted = mastodon.read(&answer(200, &[], r#"{"id":"a/b"}"#)).unwrap();
    let refused = mastodon.delete(&posted).unwrap_err();
    assert_eq!(refused.reason(), Kind::BadId);
    let kept = Posted::kept(Vendor::Mastodon, "a/b").unwrap_err();
    assert_eq!(kept.reason(), Kind::BadId);
    let kept = Posted::kept(Vendor::Mastodon, "1").unwrap();
    assert_eq!(kept.unusual_id(), None);
}
