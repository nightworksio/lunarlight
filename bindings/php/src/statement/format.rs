//! `Lunarlight\Statement\Format`: the formats the component reads, by the
//! name each has in every language.
//!
//! The enum's static methods name a format: `named()` takes the name a
//! caller is handed, and `detect()` the bytes of a file. Each is a handler
//! of its own, registered with the cases when PHP starts the extension
//! (`cases`).

use ext_php_rs::args::Arg;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::DataType;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;
use lunarlight_bridge::statement as bridge;

use crate::failure::refused;
use crate::{cases, failure};

/// A format this component reads, by the name it has in every language.
#[php_enum]
#[php(name = "Lunarlight\\Statement\\Format")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// CAMT.052, the account report during the day.
    #[php(value = "camt052")]
    Camt052,
    /// CAMT.053, the statement of a day.
    #[php(value = "camt053")]
    Camt053,
    /// CAMT.054, the notification of single bookings.
    #[php(value = "camt054")]
    Camt054,
    /// MT940, the SWIFT customer statement.
    #[php(value = "mt940")]
    Mt940,
    /// CODA, the coded statement of Belgian banks.
    #[php(value = "coda")]
    Coda,
    /// The activity export of a PayPal account.
    #[php(value = "paypal-csv")]
    PaypalCsv,
    /// The CSV export of ASN Bank.
    #[php(value = "asn-csv")]
    AsnCsv,
    /// The CSV export of ING in the Netherlands.
    #[php(value = "ing-nl-csv")]
    IngNlCsv,
    /// The CSV export of N26.
    #[php(value = "n26-csv")]
    N26Csv,
    /// The CSV export of Revolut.
    #[php(value = "revolut-csv")]
    RevolutCsv,
}

/// Registers `Format`, whose static methods name a format, when PHP starts
/// the extension.
///
/// # Errors
///
/// Where PHP refuses it, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    let format = DataType::object(Format::CLASS_NAME);
    cases::register_with::<Format>(
        Vec::new(),
        vec![
            FunctionBuilder::new("named", named)
                .arg(name_parameter())
                .returns(format, false, false),
            FunctionBuilder::new("detect", detect)
                .arg(cases::bytes())
                .returns(format, false, true),
        ],
    )
}

/// The parameter of `Format::named()`.
fn name_parameter() -> Arg<'static> {
    Arg::new("name", DataType::String)
}

/// The case the bridge names a format by, which the enum is declared from.
///
/// # Errors
///
/// An `Error` that names the format where no case is, which no format of
/// the bridge's own is. It is made before it is known to be needed, as a
/// closure for it would be code no call runs.
fn case(name: &str) -> Result<Format, PhpException> {
    let unknown = failure::failed("a format", format_args!("no case is {name:?}"));
    Format::try_from(name).or(Err(unknown))
}

/// `Format::named()`: the format `name` names, for a caller that is handed
/// a format by its name. Unlike `from()`, it refuses a name there is not in
/// the words every language refuses it in: a `ValueError`.
extern "C" fn named(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let mut name = name_parameter();
        if call.parser().arg(&mut name).parse().is_err() {
            return;
        }
        let format = cases::given::<String>(&mut name, "name").and_then(|name| {
            let named = bridge::format(&name).map_err(|failure| refused(&failure))?;
            case(&named)
        });
        cases::answer(answered, format);
    });
}

/// `Format::detect()`: the format `bytes` are in, by how they start, or
/// null where it is none this component reads. Only the start is looked at
/// and no entry is parsed, so the answer is a promise of nothing: the
/// reader still decides whether the file can be read.
extern "C" fn detect(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let mut bytes = cases::bytes();
        if call.parser().arg(&mut bytes).parse().is_err() {
            return;
        }
        let format = cases::given::<BinarySlice<u8>>(&mut bytes, "bytes").and_then(|bytes| {
            bridge::detect(bytes.into())
                .map(|name| case(&name))
                .transpose()
        });
        cases::answer(answered, format);
    });
}
