//! The contract of a Moth application: an operation described for each
//! route a client calls, kept in the application.

use lunarlight_moth::{App, Feature, Hold};

use crate::carrier::Carrier;
use crate::contract::Contract;
use crate::delivery::Delivery;
use crate::error::{Error, Kind};
use crate::operation::Operation;

/// What an application gains with this crate: an operation described for
/// each route a client calls, and its [`Contract`].
///
/// The core names no type a handler reads or answers with, so each route
/// a client calls is described after it is added, by the method and the
/// template it was added with, and the description is held to it: an
/// operation of a route the application does not have is refused. The
/// contract is a part of the application, as the core keeps what a feature
/// crate adds. A route that is not described
/// is not in the contract: a webhook, a health check, a page. A route added
/// in a group is described by its whole template, the group's prefix and
/// its own.
///
/// ```
/// use lunarlight_moth::App;
/// use lunarlight_moth_contract::{AppContract, Operation, Typed};
///
/// struct Note;
///
/// impl Typed for Note {
///     const NAME: &str = "Note";
///     const SCHEMA: &str = r#"{"type": "object", "properties": {"text": {"type": "string"}}, "required": ["text"]}"#;
/// }
///
/// async fn show() -> &'static str {
///     "{\"text\": \"Buy milk\"}"
/// }
///
/// let app = App::new(())
///     .get("/notes/{id}", show)?
///     .describe(Operation::get("show note", "/notes/{id}").answers::<Note>(200))?;
/// let contract = app.contract().ok_or("the application describes a route")?;
/// assert_eq!(contract.operations().len(), 1);
///
/// let unrouted = App::new(()).describe(Operation::delete("forget note", "/notes/{id}"));
/// assert_eq!(unrouted.err().map(|error| error.kind()), Some("unrouted"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait AppContract: Sized {
    /// The application, with `operation` described in its contract, going
    /// where its route is, as `lunarlight_moth::Group::retired` has it, and
    /// asked with an `Idempotency-Key` where its route is, as
    /// `lunarlight_moth::Group::idempotent` has it.
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::Unrouted`] where the application
    /// routes nothing of the operation's method to a template written as
    /// its is, of the kind [`Kind::Retirement`] where the operation says it
    /// goes and its route does not say the same, of the kind
    /// [`Kind::IdempotencyKey`] where it says it is asked with a key and its
    /// route is not asked so, and as [`Contract::with`] refuses it
    /// otherwise.
    fn describe(self, operation: Operation) -> Result<Self, Error>;

    /// The application, whose contract's operations but a public one are
    /// sent with a credential as `carrier` says, and as the application's
    /// own admission reads it.
    ///
    /// # Errors
    ///
    /// [`Error`] as [`Contract::guarded_by`] refuses the carrier.
    fn guarded_by(self, carrier: Carrier) -> Result<Self, Error>;

    /// The application, whose contract names the webhook `delivery` among
    /// those it sends. The application lists each here: sending one is code
    /// of its own, which the contract does not see.
    ///
    /// ```
    /// use lunarlight_moth::App;
    /// use lunarlight_moth_contract::{AppContract, Delivery, Typed};
    ///
    /// struct Shipped;
    ///
    /// impl Typed for Shipped {
    ///     const NAME: &str = "Shipped";
    ///     const SCHEMA: &str = r#"{"type": "object", "properties": {"order": {"type": "string"}}, "required": ["order"]}"#;
    /// }
    ///
    /// let app = App::new(()).sends(Delivery::of::<Shipped>("order.shipped"))?;
    /// let contract = app.contract().ok_or("the application sends a webhook")?;
    /// assert_eq!(contract.deliveries().len(), 1);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error`] as [`Contract::sending`] refuses the webhook.
    fn sends(self, delivery: Delivery) -> Result<Self, Error>;

    /// Its contract: each route described, in the order they were. None
    /// where nothing is described.
    fn contract(&self) -> Option<&Contract>;
}

/// It is read, and leaves its application's host nothing to run.
impl Feature for Contract {
    fn work(&self) -> Option<&'static str> {
        None
    }
}

impl<C: Send + Sync + 'static, K: Hold> AppContract for App<C, K> {
    fn describe(mut self, operation: Operation) -> Result<Self, Error> {
        let routed = self.routes().any(|(method, template)| {
            method.as_str() == operation.method.as_str() && template.as_str() == operation.template
        });
        if !routed {
            let at = format!("{} {}", operation.method.as_str(), operation.template);
            return Err(Error::new(Kind::Unrouted, &at));
        }
        let method = operation.method.as_str().parse::<http::Method>().ok();
        let (going, keyed) = method.map_or((None, None), |method| {
            let going = self.retirement(&method, &operation.template);
            (going.cloned(), self.keyed(&method, &operation.template))
        });
        let other = if operation.retirement.is_some() && operation.retirement != going {
            Some(Kind::Retirement)
        } else if operation.keyed.is_some() && operation.keyed != keyed {
            Some(Kind::IdempotencyKey)
        } else {
            None
        };
        if let Some(kind) = other {
            let at = format!("{} {}", operation.method.as_str(), operation.template);
            return Err(Error::new(kind, &at));
        }
        let operation = Operation {
            retirement: going,
            keyed,
            ..operation
        };
        let contract = self.take_feature::<Contract>().unwrap_or_default();
        Ok(self.keep(contract.with(operation)?))
    }

    fn guarded_by(mut self, carrier: Carrier) -> Result<Self, Error> {
        let contract = self.take_feature::<Contract>().unwrap_or_default();
        Ok(self.keep(contract.guarded_by(carrier)?))
    }

    fn sends(mut self, delivery: Delivery) -> Result<Self, Error> {
        let contract = self.take_feature::<Contract>().unwrap_or_default();
        Ok(self.keep(contract.sending(delivery)?))
    }

    fn contract(&self) -> Option<&Contract> {
        self.feature::<Contract>()
    }
}

#[cfg(test)]
mod tests;
