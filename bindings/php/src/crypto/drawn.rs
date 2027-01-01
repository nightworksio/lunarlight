//! Where a sealed value's nonce, a sealed box's key pair, a coded body's
//! salt and a private key are drawn from: the `Random\Randomizer` the
//! caller hands over, or PHP's own `random_bytes()` where it hands none.
//!
//! The crate's implementations draw through a source of random bytes they
//! hold, which is `Sync`, and draw as often as each needs: a push message
//! draws its key's scalar again where one is not below the curve's order,
//! then its salt. So each draw asks PHP for as many bytes as it needs then,
//! which is what a randomizer over a seeded engine hands out in the same
//! order every time, and a source that runs out runs out where the crate
//! would. A PHP value is not `Sync`, so the randomizer is lent for the call
//! (`lent`), and `Drawn` holds where: a draw on another thread, or once the
//! call is done, finds none and draws nothing.

use std::cell::RefCell;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::exception::PhpException;
use ext_php_rs::types::{ZendObject, Zval};
use ext_php_rs::zend::ExecutorGlobals;
use lunarlight_rand::{Random, RandomError};

use super::CryptoError;
use crate::lent::{self, At, Lent};
use crate::{calling, failure, php};

/// What a call was handed to draw from, and what it threw where it threw.
struct Handed {
    random: Option<Zval>,
    thrown: RefCell<Option<ZBox<ZendObject>>>,
}

/// A source of random bytes that draws each from what the call it is made
/// for was handed. The default is one a gateway's session keeps, which
/// draws from what the call running last was handed, and from PHP's own
/// `random_bytes()` where none is.
#[derive(Debug, Default)]
pub(crate) struct Drawn(Option<At>);

impl Random for Drawn {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        // It is held while PHP runs the randomizer, and nothing is borrowed:
        // what it runs may seal a value of its own.
        let handed = match self.0 {
            Some(at) => Some(at.lent::<Handed>().ok_or_else(ungiven)?),
            None => lent::last::<Handed>(),
        };
        let random = handed.as_ref().and_then(|handed| handed.random.as_ref());
        let count = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
        let answered = match random.and_then(Zval::object) {
            Some(random) => calling::method(random, "getBytes", vec![&count]).ok(),
            None => failure::call("random_bytes", vec![&count]).ok(),
        };
        if let (Some(handed), Some(thrown)) = (&handed, ExecutorGlobals::take_exception()) {
            handed.thrown.borrow_mut().get_or_insert(thrown);
        }
        let drawn = answered
            .as_ref()
            .and_then(php::bytes)
            .filter(|drawn| drawn.len() == bytes.len());
        drawn
            .map(|drawn| bytes.copy_from_slice(drawn))
            .ok_or_else(ungiven)
    }
}

/// That the randomizer gave no bytes: what a draw that answers never
/// meets. It is cold and passed by its name, so a draw that answers makes
/// nothing of it.
#[cold]
pub(crate) fn ungiven() -> RandomError {
    RandomError::unavailable("the randomizer gave no bytes")
}

/// What `work` answers, drawing from `random`, a `Random\Randomizer`, or
/// from PHP's own `random_bytes()` where it is `null` or left out.
///
/// # Errors
///
/// A `TypeError` for a randomizer of another type, asked before anything
/// is drawn, and the `CryptoError` `work` answers, with what the source
/// threw, where it threw, as the throwable before it.
pub(crate) fn drawing<T>(
    random: Option<&Zval>,
    work: impl FnOnce(&Drawn) -> Result<T, lunarlight_crypto::CryptoError>,
) -> Result<T, PhpException> {
    drawing_or(random, work, CryptoError::thrown)
}

/// What `work` answers, drawing as `drawing` draws, its refusal thrown as
/// `thrown` makes it, with what the source threw, where it threw, as the
/// throwable before it.
///
/// # Errors
///
/// A `TypeError` for a randomizer of another type, asked before anything
/// is drawn, and what `thrown` makes of the refusal `work` answers.
pub(crate) fn drawing_or<T, E>(
    random: Option<&Zval>,
    work: impl FnOnce(&Drawn) -> Result<T, E>,
    thrown: impl FnOnce(E, Option<Zval>) -> PhpException,
) -> Result<T, PhpException> {
    let random = random.filter(|random| !random.is_null());
    if let Some(random) = random {
        failure::randomizer(random)?;
    }
    let handed = Lent::of(Handed {
        random: random.map(Zval::shallow_clone),
        thrown: RefCell::new(None),
    });
    work(&Drawn(Some(handed.at()))).map_err(|error| {
        let source = handed.value().thrown.take();
        let previous = source.and_then(|source| source.into_zval(false).ok());
        thrown(error, previous)
    })
}
