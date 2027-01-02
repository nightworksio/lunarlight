//! The contract of a Moth application: an operation described for each
//! route a client calls, kept in the application.

use lunarlight_contract::{Carrier, Contract, Delivery, Error, Kind, Operation};
use lunarlight_http::PathTemplate;
use lunarlight_moth::{App, Feature, Hold};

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
/// use lunarlight_contract::Operation;
/// use lunarlight_moth::App;
/// use lunarlight_moth_contract::AppContract;
/// use lunarlight_typed::Typed;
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
    /// route is not asked so, of the kind [`Kind::AdmittedFirst`] where its
    /// route is one the application admits somebody to first and
    /// [`refusing_first`](Self::refusing_first) names no refusal, and as [`Contract::with`] refuses it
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

    /// The application, whose contract names the refusal of what
    /// `lunarlight_moth::App::admitting_first` takes, a problem of `code`
    /// answered on `status`, on each operation of a route it is taken of,
    /// those described already among them: all but one whose every path is
    /// open. A stranger may be answered it wherever they ask, so each client
    /// reads it there, and tells it from any other error.
    ///
    /// It follows `admitting_first`. An application that admits somebody
    /// first and does not name the refusal describes no such route, and does
    /// not start where one was described before. The
    /// refusal has a code where it is a problem of the application's own, or
    /// one it names with `lunarlight_moth::App::codes`.
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use http::StatusCode;
    /// use lunarlight_contract::Operation;
    /// use lunarlight_moth::{App, Extract, Incoming, Wiring};
    /// use lunarlight_moth_contract::AppContract;
    ///
    /// /// Whoever shows the pass of the office.
    /// struct Office;
    ///
    /// impl<C> Extract<C> for Office {
    ///     type Refused = StatusCode;
    ///
    ///     fn wiring() -> Wiring {
    ///         Wiring::nothing()
    ///     }
    ///
    ///     fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
    ///         let shown = incoming.headers().contains_key("x-office");
    ///         shown.then_some(Self).ok_or(StatusCode::UNAUTHORIZED)
    ///     }
    /// }
    ///
    /// let app = App::new(())
    ///     .admitting_first::<Office>(&["/sign-in"])?
    ///     .refusing_first("NOT_OF_THE_OFFICE", 401)?
    ///     .get("/sign-in", || async { "who are you?" })?
    ///     .delete("/customers/{id}", || async {})?
    ///     .describe(Operation::get("sign in", "/sign-in"))?
    ///     .describe(Operation::delete("forget customer", "/customers/{id}"))?;
    /// let contract = app.contract().ok_or("the application describes a route")?;
    /// let refusals: Vec<_> = contract.operations().iter().map(Operation::refusals).collect();
    /// assert!(refusals[0].is_empty());
    /// assert_eq!((refusals[1][0].code(), refusals[1][0].status()), ("NOT_OF_THE_OFFICE", 401));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::AdmittedFirst`] where the application
    /// takes nothing before it looks for a route, of the kind
    /// [`Kind::Conflict`] where an operation described already refuses with
    /// `code` on another status, and as [`Contract::with`] refuses the
    /// problem an operation names.
    fn refusing_first(self, code: &str, status: u16) -> Result<Self, Error>;

    /// The application, whose contract names the webhook `delivery` among
    /// those it sends. The application lists each here: sending one is code
    /// of its own, which the contract does not see.
    ///
    /// ```
    /// use lunarlight_contract::Delivery;
    /// use lunarlight_moth::App;
    /// use lunarlight_moth_contract::AppContract;
    /// use lunarlight_typed::Typed;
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

/// The refusal of what the application takes before it looks for a route:
/// its code and its status.
struct First(String, u16);

/// It is read as a route is described, and leaves its application's host
/// nothing to run.
impl Feature for First {
    fn work(&self) -> Option<&'static str> {
        None
    }
}

/// Each route described whose operation does not name that refusal, as
/// `GET /notes/{id}`, with its template. The application may be told whom it
/// admits first after it, so whether one had to is asked as it starts.
#[derive(Default)]
struct Unnamed(Vec<(String, PathTemplate)>);

impl Feature for Unnamed {
    fn work(&self) -> Option<&'static str> {
        None
    }

    fn unnamed(&self, admitted: &dyn Fn(&PathTemplate) -> bool, routes: &mut Vec<String>) {
        let held = self.0.iter().filter(|(_, template)| admitted(template));
        routes.extend(held.map(|(at, _)| at.clone()));
    }
}

/// The application's contract, as the core keeps what a feature crate adds:
/// a type of this crate's, since the contract is another's.
#[derive(Default)]
struct Kept(Contract);

/// It is read, and leaves its application's host nothing to run.
impl Feature for Kept {
    fn work(&self) -> Option<&'static str> {
        None
    }
}

impl<C: Send + Sync + 'static, K: Hold> AppContract for App<C, K> {
    fn describe(mut self, operation: Operation) -> Result<Self, Error> {
        let (method, template) = (operation.method().as_str(), operation.template());
        let at = format!("{method} {template}");
        let route = self.routes().find(|(routed, routed_template)| {
            routed.as_str() == method && routed_template.as_str() == template
        });
        let Some((_, path)) = route else {
            return Err(Error::new(Kind::Unrouted, &at));
        };
        let (path, admitted) = (path.clone(), self.admits_first(path));
        let (going, keyed) = method
            .parse::<http::Method>()
            .map_or((None, None), |method| {
                let going = self.retirement(&method, template);
                (going.cloned(), self.keyed(&method, template))
            });
        let said = operation.retirement();
        let other = if said.is_some() && said != going.as_ref() {
            Some(Kind::Retirement)
        } else if operation.asks_a_key().is_some() && operation.asks_a_key() != keyed {
            Some(Kind::IdempotencyKey)
        } else {
            None
        };
        if let Some(kind) = other {
            return Err(Error::new(kind, &at));
        }
        let mut operation = match going {
            Some(going) => operation.retired(going),
            None => operation,
        };
        if let Some(keyed) = keyed {
            operation = operation.keyed(keyed);
        }
        if admitted {
            let first = self.feature::<First>();
            let First(code, status) = first.ok_or_else(|| Error::new(Kind::AdmittedFirst, &at))?;
            operation = operation.refusing(code, *status)?;
        } else {
            let mut unnamed = self.take_feature::<Unnamed>().unwrap_or_default();
            unnamed.0.push((at, path));
            self = self.keep(unnamed);
        }
        let Kept(contract) = self.take_feature::<Kept>().unwrap_or_default();
        Ok(self.keep(Kept(contract.with(operation)?)))
    }

    fn guarded_by(mut self, carrier: Carrier) -> Result<Self, Error> {
        let Kept(contract) = self.take_feature::<Kept>().unwrap_or_default();
        Ok(self.keep(Kept(contract.guarded_by(carrier)?)))
    }

    fn refusing_first(mut self, code: &str, status: u16) -> Result<Self, Error> {
        if !self.is_admitting_first() {
            return Err(Error::new(Kind::AdmittedFirst, code));
        }
        if let Some(Kept(contract)) = self.take_feature::<Kept>() {
            let named = contract.refusing_on(code, status, |path| self.admits_first(path))?;
            self = self.keep(Kept(named));
        }
        if let Some(mut unnamed) = self.take_feature::<Unnamed>() {
            unnamed
                .0
                .retain(|(_, template)| !self.admits_first(template));
            self = self.keep(unnamed);
        }
        Ok(self.keep(First(code.to_owned(), status)))
    }

    fn sends(mut self, delivery: Delivery) -> Result<Self, Error> {
        let Kept(contract) = self.take_feature::<Kept>().unwrap_or_default();
        Ok(self.keep(Kept(contract.sending(delivery)?)))
    }

    fn contract(&self) -> Option<&Contract> {
        self.feature::<Kept>().map(|Kept(contract)| contract)
    }
}

#[cfg(test)]
mod tests;
