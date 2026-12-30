//! The refusals of a policy, and where a connection may lead: an entry of
//! a list of hosts that is no host, a list of pins that cannot be read, and
//! a proxy's URL no connection goes through. Each says what is wrong and
//! where, and never what the list or the URL says: either may carry a
//! credential pasted where it does not belong.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_egress::NotAPinList as PinRefusal;

use crate::entries::invalid_argument_exception;
use crate::http::held;
use crate::http::refusal::{Kind, kinds};
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{Made, thrown_by_factories};

kinds!(
    /// Where a connection may lead.
    Outward = "Lunarlight\\Egress\\Outward", default Only, into_and_from lunarlight_egress::Outward, [
        /// Out on the internet only: a host that stands for any internal
        /// address is refused. Each name is looked up once, and the
        /// connection is held to the addresses that were judged.
        Only = "Only": "only",
        /// Out on the internet as far as the URL itself says: a name that
        /// leads inward is not caught. For a host that looks names up
        /// itself, which this one does not.
        NamesUnchecked = "NamesUnchecked": "names_unchecked",
        /// Anywhere, the network this process is on included. A URL anybody
        /// else may choose must not be opened under it.
        InternalAllowed = "InternalAllowed": "internal_allowed",
    ]
);

kinds!(
    /// What is wrong with a proxy's URL.
    ProxyFault = "Lunarlight\\Egress\\ProxyFault", default Unreadable, [
        /// The URL cannot be read.
        Unreadable = "Unreadable": "unreadable",
        /// The URL is not an `http` or an `https` one.
        Scheme = "Scheme": "scheme",
        /// The URL carries a user and is an `http` one, so who asks would
        /// be sent in the clear, and the policy does not send it so.
        InTheClear = "InTheClear": "in_the_clear",
        /// The user or the password cannot be written as HTTP Basic.
        User = "User": "user",
    ]
);

/// An entry of a list of hosts that is not a host: where it stands, what
/// is wrong with it and the byte it is at, and never what it says, which
/// may be a whole URL with a credential in it. Only the extension makes
/// one.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Egress\\NotAHost")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct NotAHost(Option<lunarlight_egress::NotAHost>);

#[php_impl]
impl NotAHost {
    /// Where the entry stands in the list, the first being 1.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_place(&self) -> Result<i64, PhpException> {
        Ok(whole(held(self.0.as_ref())?.place()))
    }

    /// The byte of the entry the fault is at, the first being 0.
    ///
    /// # Errors
    ///
    /// As `place`.
    #[php(getter)]
    pub fn get_at(&self) -> Result<i64, PhpException> {
        Ok(whole(held(self.0.as_ref())?.at()))
    }

    /// What is wrong with the entry, in `snake_case`: a host name's fault
    /// as `HostNameError` names it, `address`, `unreached`, or `labels`
    /// where a list of hosts of one label names one with more.
    ///
    /// # Errors
    ///
    /// As `place`.
    #[php(getter)]
    pub fn get_reason(&self) -> Result<&'static str, PhpException> {
        Ok(held(self.0.as_ref())?.reason().name())
    }

    /// The kind of the refusal, `not_a_host`, the same in every language.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    pub fn kind(&self) -> Result<&'static str, PhpException> {
        Ok(held(self.0.as_ref())?.kind())
    }
}

impl NotAHost {
    /// The crate's refusal, to be thrown.
    pub(crate) fn thrown(refused: lunarlight_egress::NotAHost) -> PhpException {
        Made::told(refused, Self).thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for NotAHost {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(held(self.0.as_ref())?, code))
    }
}

/// A list of pins that cannot be read: what is wrong and the line it is
/// on, and never what the list says, as a line that is no pin may be a key
/// pasted there. Only the extension makes one.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Egress\\NotAPinList")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct NotAPinList(Option<PinRefusal>);

#[php_impl]
impl NotAPinList {
    /// What is wrong, in `snake_case`: `too_large`, `not_a_pin`,
    /// `duplicate`, `too_many` or `empty`.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_reason(&self) -> Result<&'static str, PhpException> {
        Ok(held(self.0.as_ref())?.kind())
    }

    /// The line of the list the fault is on, the first being 1, or `null`
    /// where the whole list is refused for its length. It is not `line`,
    /// which is the exception's own: the line of PHP it was thrown at.
    ///
    /// # Errors
    ///
    /// As `reason`.
    #[php(getter)]
    pub fn get_list_line(&self) -> Result<Option<i64>, PhpException> {
        let refused = held(self.0.as_ref())?;
        let whole_list = matches!(
            refused.reason(),
            lunarlight_egress::PinListFault::TooLarge { .. }
        );
        Ok((!whole_list).then(|| whole(refused.line())))
    }

    /// The kind of the refusal: what is wrong, as `reason` says it.
    ///
    /// # Errors
    ///
    /// As `reason`.
    pub fn kind(&self) -> Result<&'static str, PhpException> {
        self.get_reason()
    }
}

impl NotAPinList {
    /// The crate's refusal, to be thrown.
    pub(crate) fn thrown(refused: PinRefusal) -> PhpException {
        Made::told(refused, Self).thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for NotAPinList {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(held(self.0.as_ref())?, code))
    }
}

/// A proxy's URL no connection goes through: what is wrong, and never what
/// the URL says, which may carry a password. Only the extension makes one.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Egress\\NotAProxy")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct NotAProxy(Option<lunarlight_egress::NotAProxy>);

#[php_impl]
impl NotAProxy {
    /// What is wrong with the URL.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, or the crate names
    /// a fault PHP has no case for, which no build of the extension's own
    /// crate does.
    #[php(getter)]
    pub fn get_reason(&self) -> Result<ProxyFault, PhpException> {
        let fault = held(self.0.as_ref())?.reason().name();
        let unknown = fault;
        ProxyFault::of(fault)
            .ok_or(unknown)
            .map_err(crate::failure::uncased)
    }

    /// What is wrong with the URL.
    ///
    /// # Errors
    ///
    /// As `reason`.
    pub fn reason(&self) -> Result<ProxyFault, PhpException> {
        self.get_reason()
    }

    /// The kind of the refusal, `not_a_proxy`, the same in every language;
    /// `reason` says what is wrong.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    pub fn kind(&self) -> Result<&'static str, PhpException> {
        Ok(held(self.0.as_ref())?.kind())
    }
}

impl NotAProxy {
    /// The crate's refusal, to be thrown.
    pub(crate) fn thrown(refused: lunarlight_egress::NotAProxy) -> PhpException {
        Made::told(refused, Self).thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for NotAProxy {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(held(self.0.as_ref())?, code))
    }
}
