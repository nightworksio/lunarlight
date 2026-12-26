//! The webhooks an application sends, as a document names them: each under
//! its name in `webhooks`, a path item of one `post`.
//!
//! `OpenAPI` 3.1 and 3.2 write them alike. A `post` is what a subscriber
//! implements, so its body is what the application sends, and it answers
//! any status of success to say it took it. Its `security` is of none, as
//! the credential of the contract is one a caller of the service has and a
//! subscriber does not ask for.

use lunarlight_json::{New, Node};

use super::{component, content, object, schema, unread};
use crate::delivery::Delivery;
use crate::error::Error;
use crate::media::JSON;

/// The key of a document's webhooks.
pub(crate) const WEBHOOKS: &str = "webhooks";

/// The key of a webhook's one operation: each is sent with `POST`.
pub(crate) const POST: &str = "post";

/// The status a subscriber answers with: any of success.
const TAKEN: &str = "2XX";

/// `delivery`, whose type is at `place` in the document, as its path item.
pub(super) fn written<'a>(delivery: &'a Delivery, place: &'a str) -> New<'a> {
    let mut members = Vec::new();
    if let Some(doc) = &delivery.doc {
        members.push(("description", New::String(doc)));
    }
    let body = New::Object(vec![
        ("required", New::Bool(true)),
        ("content", content(JSON, schema(place))),
    ]);
    let taken = New::Object(vec![(
        "description",
        New::String("The subscriber took it."),
    )]);
    members.extend([
        ("security", New::Array(Vec::new())),
        ("requestBody", body),
        ("responses", New::Object(vec![(TAKEN, taken)])),
    ]);
    New::Object(vec![(POST, New::Object(members))])
}

/// Each webhook of the document `root`, as [`written`] writes one: one of
/// another method, or whose body is not JSON of a component, is not as a
/// document is written.
pub(super) fn read(root: Node<'_>) -> Result<Vec<Delivery>, Error> {
    let Some(webhooks) = root.get(WEBHOOKS.into()) else {
        return Ok(Vec::new());
    };
    object(webhooks)?.into_iter().map(delivery).collect()
}

/// The webhook the path item `item` is.
fn delivery(item: Node<'_>) -> Result<Delivery, Error> {
    let members = object(item)?;
    let [post] = members.as_slice() else {
        return Err(unread(item));
    };
    if post.name() != POST {
        return Err(unread(*post));
    }
    let body = ["requestBody", "content", JSON, "schema", "$ref"]
        .into_iter()
        .try_fold(*post, |node, key| node.get(key.into()))
        .and_then(|place| component(place.as_str()?))
        .ok_or_else(|| unread(*post))?;
    let doc = post.get("description".into()).and_then(|doc| doc.as_str());
    let delivery = Delivery::named(item.name(), &body);
    Ok(match doc {
        Some(doc) => delivery.doc(doc),
        None => delivery,
    })
}

#[cfg(test)]
mod tests;
