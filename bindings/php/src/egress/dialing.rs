//! A dial judged for the application's own client: where its host leads,
//! looked up once as PHP looks a name up, and the addresses the client may
//! connect to.
//!
//! The crate asks a resolver that is `Sync`, which no callable of PHP's
//! is, so the callable is lent for the call (`lent`) and the resolver holds
//! where. Whatever it throws is a name that could not be looked up, kept as
//! the throwable before the refusal; an answer that is no list of addresses
//! is the caller's mistake, and its `TypeError` is thrown instead.

use std::cell::RefCell;
use std::net::IpAddr;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::convert::IntoZval as _;
use ext_php_rs::exception::PhpException;
use ext_php_rs::types::{ZendCallable, ZendObject, Zval};
use ext_php_rs::zend::ExecutorGlobals;
use lunarlight_egress::{Egress, Policy, Resolver, Unresolved, outward};
use lunarlight_socket::Dial;

use super::Inward;
use crate::lent::{At, Lent};
use crate::polled::at_once;
use crate::{calling, failure};

/// The function of PHP's that looks a name up where the caller hands none.
const LOOKUP: &str = "gethostbynamel";

/// What a call was handed to look a name up with, what it threw where it
/// threw, and what failed where it answered no addresses.
struct Handed {
    lookup: Option<Zval>,
    thrown: RefCell<Option<ZBox<ZendObject>>>,
    failed: RefCell<Option<PhpException>>,
}

/// A resolver that looks each name up through what the call it is made for
/// was handed.
struct Names(At);

impl Resolver for Names {
    fn addresses(
        &self,
        host: &str,
    ) -> impl Future<Output = Result<Vec<IpAddr>, Unresolved>> + Send {
        let found = looked_up(self.0, host);
        std::future::ready(found.ok_or_else(|| Unresolved::new("the lookup answered nothing")))
    }
}

/// The addresses the callable lent `at` answers for `host`, or none where it
/// threw, answered `false` or what is no list of them, or there is none to
/// call.
fn looked_up(at: At, host: &str) -> Option<Vec<IpAddr>> {
    let held = at.lent::<Handed>()?;
    let callable = match &held.lookup {
        Some(lookup) => calling::callable(lookup),
        None => ZendCallable::try_from_name(LOOKUP),
    };
    let answered = calling::call(&callable.ok()?, vec![&host]);
    if let Some(thrown) = ExecutorGlobals::take_exception() {
        *held.thrown.borrow_mut() = Some(thrown);
        return None;
    }
    let answered = answered.ok()?;
    if answered.is_false() {
        return None;
    }
    let read = read(&answered);
    if read.is_none() {
        let wanted = "a lookup answers false, or a list of addresses, each as a text";
        *held.failed.borrow_mut() = Some(failure::type_error(wanted));
    }
    read
}

/// The addresses `answered` lists, or none where it is no list of them.
fn read(answered: &Zval) -> Option<Vec<IpAddr>> {
    let listed = answered.array()?;
    let addresses = listed.values().map(|address| {
        let text = address.str()?;
        lunarlight_ip::read(text).ok()
    });
    addresses.collect()
}

/// `dial`, as `policy` lets it be made, its name looked up by `lookup`, or by
/// PHP's own where it is left out or `null`.
///
/// # Errors
///
/// A `TypeError` where `lookup` is no callable, asked before anything is
/// looked up, or where it answered no addresses, and an `Inward` where the
/// policy does not let the dial be made.
pub(super) fn dialing(
    policy: Policy,
    dial: Dial,
    lookup: Option<&Zval>,
) -> Result<Dial, PhpException> {
    let lookup = lookup.filter(|lookup| !lookup.is_null());
    if lookup.is_some_and(|lookup| calling::callable(lookup).is_err()) {
        return Err(failure::type_error(
            "a callable that looks a name up was expected",
        ));
    }
    let handed = Lent::of(Handed {
        lookup: lookup.map(Zval::shallow_clone),
        thrown: RefCell::new(None),
        failed: RefCell::new(None),
    });
    let egress = Egress::new((), Names(handed.at()), policy);
    let judged = at_once(egress.dialing(dial), outward::Inward::Nowhere);
    if let Some(failed) = handed.value().failed.take() {
        return Err(failed);
    }
    judged.map_err(|why| {
        let source = handed.value().thrown.take();
        let previous = source.and_then(|source| source.into_zval(false).ok());
        Inward::after(why, previous)
    })
}
