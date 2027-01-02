//! The webhooks a document of any writer says its service sends.

use lunarlight_json::Node;

use super::Reader;
use super::skipped::Reason;
use crate::delivery::Delivery;
use crate::error::{Error, Kind};
use crate::openapi::{POST, WEBHOOKS};

impl<'d> Reader<'d> {
    /// Each webhook of the document `root` that a contract may hold, with
    /// the operation that writes it: a `post` whose body is JSON of a
    /// component. Any other operation is listed, and what stands beside
    /// one, a path item's own words or another method.
    ///
    /// What a subscriber answers is read past: a document must say it, and
    /// a contract holds that any status of success will do.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLarge`] at the first `post` past the most webhooks that are
    /// read, of which nothing is.
    pub(super) fn deliveries(
        &mut self,
        root: Node<'d>,
    ) -> Result<Vec<(Node<'d>, Delivery)>, Error> {
        let mut found = Vec::new();
        let mut posts = 0_usize;
        // A document of 3.0 has no webhooks, and one that writes the key
        // has it listed with whatever else stands around its paths.
        let webhooks = root.get(WEBHOOKS.into()).filter(|_| !self.old);
        for webhook in webhooks.iter().flat_map(Node::children) {
            for item in webhook.children() {
                if item.name() != POST {
                    self.skips.push(Reason::Unheld, item);
                    continue;
                }
                if posts >= self.skips.limits.most_webhooks() {
                    return Err(Error::new(Kind::TooLarge, "/webhooks"));
                }
                posts = posts.saturating_add(1);
                match self.delivery(webhook.name(), item) {
                    Some(delivery) => found.push((item, delivery)),
                    None => self.skips.push(Reason::Unheld, item),
                }
            }
        }
        Ok(found)
    }

    /// The webhook `name` that the operation `item` writes, where its body
    /// is JSON of a component.
    fn delivery(&mut self, name: &str, item: Node<'d>) -> Option<Delivery> {
        let written = item.get("requestBody".into())?;
        let body = Self::resolved(
            &mut self.skips,
            self.latest,
            &self.bodies,
            "requestBodies",
            written,
        )?;
        let json = self.json(body.get("content".into())?)?;
        let json = self.media(json).ok()?;
        let payload = self.named(json.get("schema".into())?)?;
        self.skips.rest(json, &["schema"]);
        self.skips.rest(body, &["required", "content"]);
        self.skips.rest(
            item,
            &["description", "requestBody", "responses", "security"],
        );
        for requirement in item.get("security".into()).iter().flat_map(Node::children) {
            self.skips.push(Reason::Security, requirement);
        }
        let delivery = Delivery::named(name, &payload);
        let doc = item.get("description".into());
        Some(match doc.and_then(|doc| doc.as_str()) {
            Some(doc) => delivery.doc(doc),
            None => delivery,
        })
    }
}
