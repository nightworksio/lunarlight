//! `Lunarlight\Json\RpcCall`, `RpcFailure` and `RpcReply`: a call and a
//! server's reply, written as compact JSON.

use std::sync::Arc;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_json::rpc::{Call, Failure, Params, Reply};

use super::{HeldId, RpcVersion};
use crate::failure;
use crate::json::edit::{Held, NewValue, new};
use crate::thrown::made_by_factories;

/// The parameters of a call, as PHP holds them.
#[derive(Clone)]
enum HeldParams {
    Positional(Vec<Arc<Held>>),
    Named(Vec<(String, Arc<Held>)>),
}

/// A call to write: its version, its method, its parameters where it has
/// them, and its id, without which it is a notification in 2.0.
#[php_class]
#[php(name = "Lunarlight\\Json\\RpcCall")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct RpcCall {
    version: RpcVersion,
    method: String,
    params: Option<HeldParams>,
    id: Option<HeldId>,
}

#[php_impl]
impl RpcCall {
    /// A call of `method` in `version`, with no parameters and no id.
    pub fn __construct(version: RpcVersion, method: String) -> Self {
        Self {
            version,
            method,
            params: None,
            id: None,
        }
    }

    /// The same call, with the parameters `params`, a list of `NewValue`s,
    /// in their order.
    ///
    /// # Errors
    ///
    /// A `TypeError` where an item is not a `NewValue`.
    #[php(sensitive(params))]
    pub fn with_positional(&self, params: &ZendHashTable) -> PhpResult<Self> {
        let made = NewValue::array(params)?;
        let Held::Array(items) = &*made.0 else {
            return Err(failure::type_error("parameters are a list of NewValues"));
        };
        Ok(Self {
            params: Some(HeldParams::Positional(items.clone())),
            ..self.clone()
        })
    }

    /// The same call, with the parameters `params`, each `[name, value]`,
    /// in their order.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a member is not a name and a `NewValue`.
    #[php(sensitive(params))]
    pub fn with_named(&self, params: &ZendHashTable) -> PhpResult<Self> {
        let made = NewValue::object(params)?;
        let Held::Object(members) = &*made.0 else {
            return Err(failure::type_error("parameters are [name, NewValue] pairs"));
        };
        Ok(Self {
            params: Some(HeldParams::Named(members.clone())),
            ..self.clone()
        })
    }

    /// The same call, with the id `id`: a string, a `JsonNumber` or `null`.
    ///
    /// # Errors
    ///
    /// A `TypeError` for any other value.
    pub fn with_id(&self, id: &Zval) -> PhpResult<Self> {
        Ok(Self {
            id: Some(HeldId::given(id)?),
            ..self.clone()
        })
    }

    /// Whether it is answered with nothing: it has no id, or, in 1.0, the
    /// id `null`.
    pub fn is_notification(&self) -> bool {
        self.call().is_notification()
    }

    /// It written as compact JSON.
    pub fn compact(&self) -> String {
        self.call().compact()
    }
}

impl RpcCall {
    /// The crate's call, which borrows it.
    fn call(&self) -> Call<'_> {
        let mut call = Call::new(self.version.read(), &self.method);
        if let Some(params) = &self.params {
            call = call.params(match params {
                HeldParams::Positional(items) => {
                    Params::Positional(items.iter().map(|item| new(item)).collect())
                }
                HeldParams::Named(members) => Params::Named(
                    members
                        .iter()
                        .map(|(name, value)| (name.as_str(), new(value)))
                        .collect(),
                ),
            });
        }
        if let Some(id) = &self.id {
            call = call.id(id.id());
        }
        call
    }
}

/// An error a server answers with: its code, its message, and the data
/// that says more, where there is any.
#[php_class]
#[php(name = "Lunarlight\\Json\\RpcFailure")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct RpcFailure {
    code: i64,
    message: String,
    data: Option<Arc<Held>>,
}

#[php_impl]
impl RpcFailure {
    /// The code of a text that is no JSON.
    const PARSE_ERROR: i64 = -32_700;
    /// The code of a request that is no JSON-RPC request.
    const INVALID_REQUEST: i64 = -32_600;
    /// The code of a method the server does not have.
    const METHOD_NOT_FOUND: i64 = -32_601;
    /// The code of parameters the method does not take.
    const INVALID_PARAMS: i64 = -32_602;
    /// The code of an error within the server.
    const INTERNAL_ERROR: i64 = -32_603;

    /// The error of `code`, saying `message`, with no data.
    pub fn __construct(code: i64, message: String) -> Self {
        Self {
            code,
            message,
            data: None,
        }
    }

    /// The standard error of a text that is no JSON.
    pub fn parse_error() -> Self {
        Self::standard(&Failure::PARSE_ERROR)
    }

    /// The standard error of a request that is no JSON-RPC request.
    pub fn invalid_request() -> Self {
        Self::standard(&Failure::INVALID_REQUEST)
    }

    /// The standard error of a method the server does not have.
    pub fn method_not_found() -> Self {
        Self::standard(&Failure::METHOD_NOT_FOUND)
    }

    /// The standard error of parameters the method does not take.
    pub fn invalid_params() -> Self {
        Self::standard(&Failure::INVALID_PARAMS)
    }

    /// The standard error of an error within the server.
    pub fn internal_error() -> Self {
        Self::standard(&Failure::INTERNAL_ERROR)
    }

    /// The same error, with `data`, which says more.
    #[php(sensitive(data))]
    pub fn with_data(&self, data: &NewValue) -> Self {
        Self {
            data: Some(Arc::clone(&data.0)),
            ..self.clone()
        }
    }

    /// Its code.
    #[php(getter)]
    pub fn get_code(&self) -> i64 {
        self.code
    }

    /// Its message.
    pub fn message(&self) -> String {
        self.message.clone()
    }
}

impl RpcFailure {
    /// One of the specification's errors, as the crate writes it.
    fn standard(failure: &Failure<'static>) -> Self {
        Self::__construct(failure.code(), failure.message().to_owned())
    }

    /// The crate's error, which borrows it.
    fn failure(&self) -> Failure<'_> {
        let failure = Failure::new(self.code, &self.message);
        match &self.data {
            Some(data) => failure.data(new(data)),
            None => failure,
        }
    }
}

/// A server's answer to a call: a result, or an error.
#[derive(Clone)]
enum Outcome {
    Result(Arc<Held>),
    Error(RpcFailure),
}

/// The result `null`: what an object PHP makes with no constructor holds,
/// which PHP never makes of a final class of an extension.
impl Default for Outcome {
    fn default() -> Self {
        Self::Result(Arc::default())
    }
}

/// A reply a server writes. Only its factories make one.
#[php_class]
#[php(name = "Lunarlight\\Json\\RpcReply")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct RpcReply {
    version: RpcVersion,
    id: HeldId,
    outcome: Outcome,
}

#[php_impl]
impl RpcReply {
    /// The reply in `version` to the call of `id`, a string, a
    /// `JsonNumber` or `null`, with its result `result`.
    ///
    /// # Errors
    ///
    /// A `TypeError` for an id of any other value.
    #[php(sensitive(result))]
    pub fn result(version: RpcVersion, id: &Zval, result: &NewValue) -> PhpResult<Self> {
        Ok(Self {
            version,
            id: HeldId::given(id)?,
            outcome: Outcome::Result(Arc::clone(&result.0)),
        })
    }

    /// The reply in `version` to the call of `id` with the error `failure`.
    ///
    /// # Errors
    ///
    /// A `TypeError` for an id of any other value.
    pub fn error(version: RpcVersion, id: &Zval, failure: &RpcFailure) -> PhpResult<Self> {
        Ok(Self {
            version,
            id: HeldId::given(id)?,
            outcome: Outcome::Error(failure.clone()),
        })
    }

    /// It written as compact JSON.
    pub fn compact(&self) -> String {
        let (version, id) = (self.version.read(), self.id.id());
        match &self.outcome {
            Outcome::Result(result) => Reply::result(version, id, new(result)).compact(),
            Outcome::Error(failure) => Reply::error(version, id, failure.failure()).compact(),
        }
    }
}
