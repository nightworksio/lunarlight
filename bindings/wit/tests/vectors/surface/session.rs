//! `session`, over the component.

use serde_json::{Value, json};

use super::secret::Secret;
use super::{Failure, typed, written};
use crate::caller::nightworksio::lunarlight::session as wit;

refused!(wit::Failure);

pub fn draw(random: &[u8]) -> Result<String, Failure> {
    let drawn = wit::draw(random)?;
    let id = String::from_utf8(drawn.id.expose()).unwrap();
    Ok(json!({ "id": id, "key": drawn.key }).to_string())
}

pub fn key(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let request: Value = serde_json::from_str(request).unwrap();
    let key = match request["written"].as_str() {
        Some(written) => wit::read_key(written)?,
        None => wit::key(secrets[0].handle)?,
    };
    Ok(json!({ "key": key }).to_string())
}

pub fn standing(request: &str) -> Result<String, Failure> {
    let session: wit::Kept = typed(request, &[]).unwrap();
    Ok(written(&wit::standing(session)?))
}

pub fn check(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let request: wit::Request<'_> = typed(request, secrets).unwrap();
    Ok(json!({ "sent": wit::check(&request)? }).to_string())
}
