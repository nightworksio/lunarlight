//! A webhook an application sends: its name, and the type of what it
//! carries, for a subscriber to read.

use lunarlight_typed::{Described, Typed, Types};

/// A webhook an application sends to whoever subscribed to it, by its name
/// and the type of its body.
///
/// An application lists each itself, with
/// [`AppContract::sends`](crate::AppContract::sends): nothing finds what
/// it sends. The contract's document names each under `webhooks`, a `POST`
/// whose body is JSON of the type, and the comparison with the contract
/// last released holds a type a subscriber reads as it holds an answer.
///
/// No client is written of one, since a subscriber is called and calls
/// nothing. The type of its body is among the types of each client.
///
/// ```
/// use lunarlight_moth_contract::{Contract, Delivery, Typed};
///
/// struct Shipped;
///
/// impl Typed for Shipped {
///     const NAME: &str = "Shipped";
///     const SCHEMA: &str = r#"{"type": "object", "properties": {"order": {"type": "string"}}, "required": ["order"]}"#;
/// }
///
/// let contract = Contract::new()
///     .sending(Delivery::of::<Shipped>("order.shipped").doc("An order left the store."))?;
/// let shipped = &contract.deliveries()[0];
/// assert_eq!((shipped.name(), shipped.body_type()), ("order.shipped", "Shipped"));
/// assert!(contract.openapi("Shop", "1.0.0").contains(r#""order.shipped": {"#));
/// # Ok::<(), lunarlight_moth_contract::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub(crate) name: String,
    pub(crate) doc: Option<String>,
    /// The type of its body.
    pub(crate) body: String,
    /// The types it brings to a contract, which holds them once it has
    /// taken it.
    pub(crate) types: Types,
}

impl Delivery {
    /// The webhook `name`, whose body is JSON of `T`. Its name is any text
    /// that holds a word, `order.shipped`, and tells it from the others.
    #[must_use]
    pub fn of<T: Typed + ?Sized>(name: &str) -> Self {
        Self::with(name, &Described::of::<T>())
    }

    /// The webhook `name`, whose body is JSON of `described`, whose schema
    /// is made when the program runs, as [`of`](Self::of) says.
    #[must_use]
    pub fn with(name: &str, described: &Described) -> Self {
        Self {
            types: described.types().clone(),
            ..Self::named(name, described.name())
        }
    }

    /// The webhook `name` of the type `body`, which its contract holds
    /// already.
    pub(crate) fn named(name: &str, body: &str) -> Self {
        Self {
            name: name.to_owned(),
            doc: None,
            body: body.to_owned(),
            types: Types::default(),
        }
    }

    /// The webhook, with `text` as when it is sent: its description in
    /// `OpenAPI`.
    #[must_use]
    pub fn doc(self, text: &str) -> Self {
        Self {
            doc: Some(text.to_owned()),
            ..self
        }
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// When it is sent, where it says.
    #[must_use]
    pub fn what(&self) -> Option<&str> {
        self.doc.as_deref()
    }

    /// The name of the type of its body.
    #[must_use]
    pub fn body_type(&self) -> &str {
        &self.body
    }
}

#[cfg(test)]
mod tests;
