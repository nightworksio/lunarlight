//! A cookie session's core.

use lunarlight_bridge::session;
use serde_json::json;
use zeroize::Zeroizing;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::secret::SecretBorrow;
use crate::bindings::exports::nightworksio::lunarlight::session::{
    Drawn, Failure, Guest, Judged, Kept, Refusal, Request as Asked, Sent,
};
use crate::crossing::{Answer, Request, answered, quiet};

refused!(Failure, Refusal);

impl Guest for Component {
    fn draw(random: Vec<u8>) -> Result<Drawn, Failure> {
        quiet();
        let drawn = Zeroizing::new(session::draw(&Zeroizing::new(random))?);
        let mut answer = Answer::of(&drawn)?;
        Ok(Drawn {
            id: answer.secret("id")?,
            key: answer.field("key")?,
        })
    }

    fn key(presented: SecretBorrow<'_>) -> Result<String, Failure> {
        let lent = Request::of(&[presented])?;
        let request = json!({ "presented": { "secret": 0 } }).to_string();
        let answer = session::key(&request, &lent.secrets())?;
        Ok(Answer::of(&answer)?.field("key")?)
    }

    fn read_key(written: String) -> Result<String, Failure> {
        quiet();
        let answer = session::key(&json!({ "written": written }).to_string(), &[])?;
        Ok(Answer::of(&answer)?.field("key")?)
    }

    fn standing(session: Kept) -> Result<Judged, Failure> {
        let request = Request::of(&session)?;
        Ok(answered(&session::standing(&request.text())?)?)
    }

    fn check(request: Asked<'_>) -> Result<Sent, Failure> {
        let request = Request::of(&request)?;
        let answer = session::check(&request.text(), &request.secrets())?;
        Ok(Answer::of(&answer)?.field("sent")?)
    }
}
