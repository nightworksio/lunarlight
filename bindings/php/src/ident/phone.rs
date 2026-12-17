//! `Lunarlight\Ident\Phone`, in ITU-T E.164's international form, and the
//! `Dialling` of the country one is written in.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::IdentError;
use super::codes::text;
use crate::failure;
use crate::thrown::made_by_factories;

/// How numbers are dialled in the country a number was written in: its
/// calling code, the trunk prefix dialled before a number within it, and
/// the exit prefix dialled before one abroad. Only `Dialling::of()` and
/// what it answers make one.
#[php_class]
#[php(name = "Lunarlight\\Ident\\Dialling")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Dialling {
    code: u16,
    trunk: String,
    exit: String,
}

/// North America's calling code with the prefixes ITU-T recommends, which
/// PHP never makes of a final class of an extension with no constructor.
impl Default for Dialling {
    fn default() -> Self {
        Self {
            code: 1,
            trunk: Dialling::TRUNK.to_owned(),
            exit: Dialling::EXIT.to_owned(),
        }
    }
}

impl Dialling {
    /// The plan the crate holds.
    fn held(plan: &lunarlight_ident::Dialling) -> Self {
        Self {
            code: plan.code(),
            trunk: plan.trunk_prefix().to_owned(),
            exit: plan.exit_prefix().to_owned(),
        }
    }

    /// The crate's plan, made again of what it holds.
    ///
    /// # Errors
    ///
    /// An `Error` where the crate reads no plan of it, which it reads of
    /// every one the extension made: it is made before it is known to be
    /// needed, as a closure for it would be code no plan runs.
    fn plan(&self) -> Result<lunarlight_ident::Dialling, PhpException> {
        let unread = failure::failed("the crate reads no plan of it", self.code);
        lunarlight_ident::Dialling::new(self.code)
            .and_then(|plan| plan.trunk(&self.trunk))
            .and_then(|plan| plan.exit(&self.exit))
            .ok_or(unread)
    }
}

#[php_impl]
impl Dialling {
    /// The trunk prefix ITU-T recommends and most countries dial.
    const TRUNK: &str = "0";

    /// The exit prefix ITU-T recommends and most countries dial.
    const EXIT: &str = "00";

    /// The most digits a prefix has: Australia's exit prefix, `0011`, is as
    /// long as one is.
    const MOST_PREFIX_DIGITS: i64 = 4;

    /// Dialling in the country of calling code `code`, from 1 to 999, with
    /// a trunk prefix of `TRUNK` and an exit prefix of `EXIT`, or `null`
    /// for a code outside them.
    pub fn of(code: i64) -> Option<Self> {
        let code = u16::try_from(code).ok()?;
        lunarlight_ident::Dialling::new(code)
            .as_ref()
            .map(Self::held)
    }

    /// The same, with the trunk prefix `prefix`: up to `MOST_PREFIX_DIGITS`
    /// digits, or nothing for a country that dials none; `null` for any
    /// other.
    ///
    /// # Errors
    ///
    /// As `Phone::readIn()`, where the crate reads no plan of it.
    pub fn with_trunk(&self, prefix: &str) -> Result<Option<Self>, PhpException> {
        Ok(self.plan()?.trunk(prefix).as_ref().map(Self::held))
    }

    /// The same, with the exit prefix `prefix`: one to `MOST_PREFIX_DIGITS`
    /// digits; `null` for any other.
    ///
    /// # Errors
    ///
    /// As `Phone::readIn()`, where the crate reads no plan of it.
    pub fn with_exit(&self, prefix: &str) -> Result<Option<Self>, PhpException> {
        Ok(self.plan()?.exit(prefix).as_ref().map(Self::held))
    }

    /// The country's calling code.
    #[php(getter)]
    pub fn get_code(&self) -> u16 {
        self.code
    }

    /// The trunk prefix, empty where the country dials none.
    #[php(getter)]
    pub fn get_trunk(&self) -> String {
        self.trunk.clone()
    }

    /// The exit prefix.
    #[php(getter)]
    pub fn get_exit(&self) -> String {
        self.exit.clone()
    }
}

/// A phone number in ITU-T E.164's international form, `+31612345678`,
/// read without any country's numbering plan. Only `Phone::read()` and
/// `Phone::readIn()` make one.
#[php_class]
#[php(name = "Lunarlight\\Ident\\Phone")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Phone {
    text: String,
    digits: String,
}

impl Phone {
    /// The number the crate read.
    fn of(phone: &lunarlight_ident::Phone) -> Self {
        Self {
            text: phone.as_str().to_owned(),
            digits: phone.digits().to_owned(),
        }
    }
}

#[php_impl]
impl Phone {
    /// The fewest digits a number has, its calling code among them.
    const LEAST_DIGITS: i64 = 7;

    /// The most digits a number has, its calling code among them, as E.164
    /// bounds them.
    const MOST_DIGITS: i64 = 15;

    /// The trunk digit written inside an international number, `+31 (0)6 …`,
    /// which a caller from outside the country does not dial.
    const TRUNK_DIGIT: &str = lunarlight_ident::TRUNK_DIGIT;

    /// The number `text` writes in international form, `+` and its digits,
    /// with any spaces, hyphens, dots, brackets and slashes between them; a
    /// `TRUNK_DIGIT` in it is left out.
    ///
    /// # Errors
    ///
    /// An `IdentError` where it holds anything else, is not in
    /// international form, starts its digits with a zero, or has fewer or
    /// more digits than a number has.
    #[php(sensitive(text))]
    pub fn read(text: BinarySlice<u8>) -> Result<Self, PhpException> {
        let phone = lunarlight_ident::Phone::read(&self::text(text)).map_err(IdentError::thrown)?;
        Ok(Self::of(&phone))
    }

    /// The number `text` writes, as it is written in the country `plan`
    /// dials in: in international form, after `+` or after the exit prefix,
    /// or as a number within the country, after its trunk prefix.
    ///
    /// # Errors
    ///
    /// An `IdentError` as `read()` throws one, and where a number not in
    /// international form does not start with the trunk prefix; an `Error`
    /// where the crate reads no plan of `plan`, which it reads of every one
    /// the extension made.
    #[php(sensitive(text))]
    pub fn read_in(text: BinarySlice<u8>, plan: &Dialling) -> Result<Self, PhpException> {
        let phone = lunarlight_ident::Phone::read_in(&self::text(text), &plan.plan()?)
            .map_err(IdentError::thrown)?;
        Ok(Self::of(&phone))
    }

    /// What a person writes between the digits of a phone number, beside a
    /// space and the separators every identifier is read past.
    pub fn separators() -> Vec<String> {
        lunarlight_ident::PHONE_SEPARATORS
            .map(String::from)
            .to_vec()
    }

    /// Its international form: `+31612345678`.
    #[php(getter)]
    pub fn get_text(&self) -> String {
        self.text.clone()
    }

    /// Its digits without the `+`, `31612345678`: what a service that
    /// matches people by a hash of their number most often hashes.
    #[php(getter)]
    pub fn get_digits(&self) -> String {
        self.digits.clone()
    }

    /// The digits dialled for it in `plan`'s country: its trunk prefix and
    /// the number within the country where it is of that country, and its
    /// exit prefix and every digit where it is of another.
    ///
    /// # Errors
    ///
    /// An `IdentError` where it is read again as no number, and an `Error`
    /// where the crate reads no plan of `plan`, neither of which the
    /// extension makes.
    pub fn dialled_from(&self, plan: &Dialling) -> Result<String, PhpException> {
        let phone = lunarlight_ident::Phone::read(&self.text).map_err(IdentError::thrown)?;
        Ok(phone.dialled_from(&plan.plan()?))
    }

    /// Its international form.
    pub fn __to_string(&self) -> String {
        self.text.clone()
    }
}
