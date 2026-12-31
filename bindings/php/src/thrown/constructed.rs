//! An exception of the extension an application makes with `new`: its
//! constructor makes the object into what the extension holds, and writes
//! what it says.

use ext_php_rs::class::RegisteredClass;
use ext_php_rs::exception::PhpException;
use ext_php_rs::zend::ce;

use super::{Made, written};

/// Makes the object the constructor `call` was called on into what `made`
/// holds, or throws why it is not one.
pub(crate) fn construct<T: RegisteredClass>(
    call: &mut ext_php_rs::zend::ExecuteData,
    made: Result<Made<T>, PhpException>,
) {
    let constructed = made.and_then(|made| {
        let this = call.get_object::<T>().ok_or(no_object())?;
        this.initialize(made.fields).map_err(PhpException::from)?;
        let this = call.get_self().ok_or(no_object())?;
        written(this, &made.message, made.said.as_ref(), made.previous)
    });
    if let Err(thrown) = constructed {
        thrown.throw();
    }
}

/// That a constructor was called with no object of its class, which PHP
/// never does: it calls a constructor on an object of its class. It is made
/// before it is known to be needed, as a closure for it would be code no
/// constructor runs.
fn no_object() -> PhpException {
    let message = "the constructor was called on no object of its class";
    PhpException::new(message.to_owned(), 0, ce::error())
}
