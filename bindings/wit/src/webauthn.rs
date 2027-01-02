//! A passkey, registered and signed in with.

use lunarlight_bridge::webauthn;
use serde_json::json;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::time::Instant;
use crate::bindings::exports::nightworksio::lunarlight::webauthn::{
    Authenticated, Begun, Failure, Guest, Refusal, Registered, User,
};
use crate::crossing::{answered, quiet};

refused!(Failure, Refusal);

impl Guest for Component {
    fn configuration(configuration: String) -> Result<(), Failure> {
        quiet();
        Ok(webauthn::configuration(&configuration)?)
    }

    fn begin_registration(
        configuration: String,
        now: Instant,
        user: User,
        excluded: Vec<String>,
        random: Vec<u8>,
    ) -> Result<Begun, Failure> {
        quiet();
        let request = json!({
            "configuration": configuration,
            "now": now,
            "user": user,
            "excluded": excluded,
        });
        Ok(answered(&webauthn::begin_registration(
            &request.to_string(),
            &random,
        )?)?)
    }

    fn begin_authentication(
        configuration: String,
        now: Instant,
        allowed: Vec<String>,
        random: Vec<u8>,
    ) -> Result<Begun, Failure> {
        quiet();
        let request = json!({ "configuration": configuration, "now": now, "allowed": allowed });
        Ok(answered(&webauthn::begin_authentication(
            &request.to_string(),
            &random,
        )?)?)
    }

    fn finish_registration(
        configuration: String,
        ceremony: String,
        response: String,
        now: Instant,
    ) -> Result<Registered, Failure> {
        quiet();
        let request = json!({
            "configuration": configuration,
            "ceremony": ceremony,
            "response": response,
            "now": now,
        });
        Ok(answered(&webauthn::finish_registration(
            &request.to_string(),
        )?)?)
    }

    fn finish_authentication(
        configuration: String,
        ceremony: String,
        response: String,
        record: String,
        now: Instant,
    ) -> Result<Authenticated, Failure> {
        quiet();
        let request = json!({
            "configuration": configuration,
            "ceremony": ceremony,
            "response": response,
            "record": record,
            "now": now,
        });
        Ok(answered(&webauthn::finish_authentication(
            &request.to_string(),
        )?)?)
    }

    fn record(json: String) -> Result<String, Failure> {
        quiet();
        Ok(webauthn::record(&json)?)
    }

    fn ceremony(json: String) -> Result<String, Failure> {
        quiet();
        Ok(webauthn::ceremony(&json)?)
    }
}
