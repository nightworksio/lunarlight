//! A function a test calls, in a build with debug assertions alone, that
//! tells what each enum [`enumeration!`] makes declares besides its cases.
//! `cases::register` gives PHP an enum's cases and the methods it is handed,
//! and nothing else the enum declares: a constructor, which PHP lets no
//! enum have, or a constant would be passed over unseen, so the test holds
//! that none declares one.

use ext_php_rs::builders::{FunctionBuilder, ModuleBuilder};
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;

use crate::cases;

/// The function, under `Lunarlight\Native\Tests\`.
pub(crate) fn tests(module: ModuleBuilder) -> ModuleBuilder {
    module.function(FunctionBuilder::new(
        "Lunarlight\\Native\\Tests\\declaredBesideCases",
        declared_beside_cases,
    ))
}

/// Each enum's name, with what it declares besides its cases.
extern "C" fn declared_beside_cases(_: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let declared = vec![
            #[cfg(feature = "cbor")]
            beside_cases::<crate::cbor::Reason>(),
            #[cfg(feature = "cbor")]
            beside_cases::<crate::cbor::Shape>(),
            #[cfg(feature = "glob")]
            beside_cases::<crate::glob::Reason>(),
            #[cfg(feature = "ident")]
            beside_cases::<crate::ident::Reason>(),
            #[cfg(feature = "ip")]
            beside_cases::<crate::ip::Reason>(),
            #[cfg(feature = "json")]
            beside_cases::<crate::json::RpcFlaw>(),
            #[cfg(feature = "secret")]
            beside_cases::<crate::secret::HostFault>(),
            #[cfg(feature = "units")]
            beside_cases::<crate::units::Reason>(),
            #[cfg(feature = "units")]
            beside_cases::<crate::units::TimeReason>(),
        ];
        cases::answer(answered, Ok(declared));
    });
}

/// `T`'s name, whether it has a constructor, and how many constants it
/// declares.
fn beside_cases<T: RegisteredClass>() -> String {
    let constructor = T::constructor().map_or("no", |_| "a");
    let constants = T::constants().len();
    let name = T::CLASS_NAME;
    format!("{name}: {constructor} constructor, {constants} constants")
}
