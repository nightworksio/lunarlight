use super::*;
use crate::{Contract, Kind};

#[test]
fn a_header_is_held_in_lower_case_and_a_bearer_token_in_authorization() {
    let header = Carrier::header("X-Token");
    assert_eq!(header.header_name(), "x-token");
    assert!(!header.is_bearer());
    let bearer = Carrier::bearer();
    assert_eq!(bearer.header_name(), "authorization");
    assert!(bearer.is_bearer());
    assert_eq!(header, Carrier::header("x-TOKEN"));
    assert_ne!(Carrier::header("authorization"), bearer);
}

#[test]
fn a_header_a_client_or_http_writes_itself_or_of_no_token_is_refused() {
    for name in [
        "accept",
        "Connection",
        "content-length",
        "Content-Type",
        "host",
        "te",
        "transfer-encoding",
        "",
        "x token",
        "x:token",
        "x-tökén",
    ] {
        let refused = Contract::new().guarded_by(Carrier::header(name));
        assert_eq!(
            refused.map_err(|error| (error.reason(), error.at().to_owned())),
            Err((Kind::Header, name.to_ascii_lowercase())),
            "{name}"
        );
    }
    for name in ["x-token", "X_Key.1", "!#$%&'*+-.^_`|~", "authorization"] {
        let taken = Contract::new().guarded_by(Carrier::header(name)).unwrap();
        assert_eq!(taken.carrier(), Some(&Carrier::header(name)));
    }
    let bearer = Contract::new().guarded_by(Carrier::bearer()).unwrap();
    assert_eq!(bearer.carrier(), Some(&Carrier::bearer()));
}
