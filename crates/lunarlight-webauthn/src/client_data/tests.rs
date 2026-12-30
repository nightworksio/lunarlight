use super::*;
use crate::testing::party;

/// Client data that writes `more` after its type, a challenge of
/// `[1; 16]` and its origin.
fn client_data(more: &str) -> String {
    format!(
        r#"{{"type":"webauthn.get","challenge":"AQEBAQEBAQEBAQEBAQEBAQ","origin":"https://example.org"{more}}}"#
    )
}

/// What `party` answers for [`client_data`] that writes `more`.
fn checked(party: &RelyingParty, more: &str) -> Result<(), &'static str> {
    party
        .check_client_data(client_data(more).as_bytes(), GET, &[1; 16])
        .map_err(|error| error.kind())
}

#[test]
fn client_data_is_checked_for_its_type_challenge_origin_and_frame() {
    let party = party("");
    assert_eq!(checked(&party, ""), Ok(()));
    assert_eq!(
        checked(
            &party,
            r#","crossOrigin":false,"tokenBinding":{"status":"present"}"#
        ),
        Ok(())
    );
    let json = br#"{"type":"webauthn.get","challenge":"AQEBAQEBAQEBAQEBAQEBAQ","origin":"https://example.org"}"#;
    assert_eq!(
        party.check_client_data(json, CREATE, &[1; 16]),
        Err(Error::new(Kind::Type))
    );
    assert_eq!(
        party.check_client_data(json, GET, &[2; 16]),
        Err(Error::new(Kind::Challenge))
    );
    let elsewhere = crate::testing::party(r#""origins":["https://example.com"]"#);
    assert_eq!(checked(&elsewhere, ""), Err("origin"));
    assert_eq!(
        checked(&party, r#","crossOrigin":true"#),
        Err("cross_origin")
    );
    assert_eq!(
        checked(&party, r#","topOrigin":"https://example.com""#),
        Err("top_origin")
    );
    let framed = crate::testing::party(r#""top_origins":["https://example.com"]"#);
    assert_eq!(
        checked(
            &framed,
            r#","crossOrigin":true,"topOrigin":"https://example.com""#
        ),
        Ok(())
    );
    // A browser that does not name the page it ran on is refused, unless
    // the relying party takes one; one not framed need name none.
    assert_eq!(
        checked(&framed, r#","crossOrigin":true"#),
        Err("top_origin")
    );
    assert_eq!(checked(&framed, r#","crossOrigin":false"#), Ok(()));
    let unnamed =
        crate::testing::party(r#""top_origins":["https://example.com"],"unnamed_top":"allowed""#);
    assert_eq!(checked(&unnamed, r#","crossOrigin":true"#), Ok(()));
    assert_eq!(
        checked(
            &unnamed,
            r#","crossOrigin":true,"topOrigin":"https://example.net""#
        ),
        Err("top_origin")
    );
    let unconfigured = crate::testing::party(r#""unnamed_top":"allowed""#);
    assert_eq!(
        checked(&unconfigured, r#","crossOrigin":true"#),
        Err("cross_origin")
    );
    assert_eq!(
        checked(
            &framed,
            r#","crossOrigin":true,"topOrigin":"https://example.net""#
        ),
        Err("top_origin")
    );
    // Client data of the most bytes is read, and a byte more is not.
    let room = MOST_CLIENT_DATA_BYTES - client_data("").len();
    assert_eq!(checked(&party, &" ".repeat(room)), Ok(()));
    assert_eq!(checked(&party, &" ".repeat(room + 1)), Err("client_data"));
}

#[test]
fn client_data_that_is_not_an_object_of_its_members_is_refused() {
    let party = party("");
    for more in [
        r#","crossOrigin":"true""#,
        r#","crossOrigin":null"#,
        r#","topOrigin":1"#,
        &format!(r#","pad":"{}""#, "p".repeat(MOST_CLIENT_DATA_BYTES)),
    ] {
        assert_eq!(checked(&party, more), Err("client_data"), "{more:.40}");
    }
    for json in [
        &b"[]"[..],
        b"{",
        b"\xff",
        br#"{"type":"webauthn.get","challenge":"AQ"}"#,
        br#"{"type":1,"challenge":"AQ","origin":"https://example.org"}"#,
        br#"{"type":"webauthn.get","challenge":1,"origin":"https://example.org"}"#,
        br#"{"type":"webauthn.get","challenge":"AQ","origin":1}"#,
    ] {
        assert_eq!(
            party.check_client_data(json, GET, &[1]),
            Err(Error::new(Kind::ClientData))
        );
    }
}
