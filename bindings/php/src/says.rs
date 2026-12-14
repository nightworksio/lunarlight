//! Cases that say what they mean, as `Lunarlight\Ip\Reason::says()`.
//!
//! A method of a case is a handler of its own, as `cases` says. Each reason
//! a crate refuses for says what it means in that crate's words, so one
//! handler answers for every such enum, by what [`Says`] makes of its case.

use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::enum_::RegisteredEnum;
use ext_php_rs::flags::DataType;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;

use crate::cases;

/// A case that says what it means.
pub(crate) trait Says: RegisteredEnum {
    /// What it means, in its crate's words.
    fn said(self) -> String;
}

/// `says()`, a method of the cases of `T`, to register with them.
pub(crate) fn method<T: Says>() -> FunctionBuilder<'static> {
    FunctionBuilder::new("says", says::<T>).returns(DataType::String, false, false)
}

/// `says()`: what the case it is called on means.
extern "C" fn says<T: Says>(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        cases::answer(answered, cases::this::<T>(call).map(T::said));
    });
}
