//! `Lunarlight\Mail\Address`, `Mailbox` and `MessageId`: an address, an
//! address with the name it is shown by, and a message's id, each read from
//! what a person or a configuration writes, over the crate's.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::MailError;
use crate::thrown::made_by_factories;

/// An address, `local@domain`, as a header and an envelope write it: a
/// dot-atom local part and an ASCII domain of host-name labels. It holds no
/// space, control character, comma, quote or angle bracket, so no text read
/// as one adds a field or a recipient. Only its static methods make one.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Address")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Address(pub(super) Option<lunarlight_mail::Address>);

#[php_impl]
impl Address {
    /// The most bytes of a local part (RFC 5321 §4.5.3.1.1).
    const MOST_LOCAL: usize = lunarlight_mail::MOST_LOCAL;

    /// The most bytes of a domain's label (RFC 1035 §2.3.4).
    const MOST_LABEL: usize = lunarlight_mail::MOST_LABEL;

    /// The most bytes of a domain DNS can look up, written with its dots.
    const MOST_DOMAIN: usize = lunarlight_mail::MOST_DOMAIN;

    /// The most bytes of an address (RFC 5321 §4.5.3.1.3).
    const MOST_ADDRESS: usize = lunarlight_mail::MOST_ADDRESS;

    /// The address `text` writes, in ASCII alone.
    ///
    /// # Errors
    ///
    /// A `MailError` of `empty`, `too_long`, `unaddressed`, `bad_local` or
    /// `bad_domain`, which repeats nothing of the text.
    pub fn parse(text: &str) -> Result<Self, PhpException> {
        lunarlight_mail::Address::parse(text)
            .map(|address| Self(Some(address)))
            .map_err(MailError::thrown)
    }

    /// The address `text` writes, as one is written with SMTPUTF8 (RFC
    /// 6531): its local part may hold characters beyond ASCII, and its
    /// domain is ASCII still.
    ///
    /// # Errors
    ///
    /// As `parse()`.
    pub fn parse_utf8(text: &str) -> Result<Self, PhpException> {
        lunarlight_mail::Address::parse_utf8(text)
            .map(|address| Self(Some(address)))
            .map_err(MailError::thrown)
    }

    /// Whether `text` is a host name, as an address's domain, an SMTP
    /// server's host or the domain mail is sent as is one: labels of ASCII
    /// letters, digits and hyphens, the last no number.
    pub fn is_host_name(text: &str) -> bool {
        lunarlight_idna::host::is_host_name(text)
    }

    /// The part before the `@`.
    ///
    /// # Errors
    ///
    /// An `Error` where the address was not made by the extension, which
    /// PHP never makes of a final class of it.
    #[php(getter)]
    pub fn get_local(&self) -> Result<String, PhpException> {
        Ok(self.held()?.local().to_owned())
    }

    /// The part after the `@`.
    ///
    /// # Errors
    ///
    /// As `$local`.
    #[php(getter)]
    pub fn get_domain(&self) -> Result<String, PhpException> {
        Ok(self.held()?.domain().to_owned())
    }

    /// Whether it is ASCII alone, as every address is without SMTPUTF8.
    ///
    /// # Errors
    ///
    /// As `$local`.
    #[php(getter)]
    pub fn get_ascii(&self) -> Result<bool, PhpException> {
        Ok(self.held()?.is_ascii())
    }

    /// Whether `other` names the same mailbox: the local part as written,
    /// the domain in any case (RFC 5321 §2.4).
    ///
    /// # Errors
    ///
    /// As `$local`, of either.
    pub fn same(&self, other: &Address) -> Result<bool, PhpException> {
        Ok(self.held()?.same(other.held()?))
    }

    /// `local@domain`.
    ///
    /// # Errors
    ///
    /// As `$local`.
    pub fn __to_string(&self) -> Result<String, PhpException> {
        Ok(self.held()?.to_string())
    }
}

impl Address {
    /// The crate's address.
    ///
    /// # Errors
    ///
    /// An `Error` where the address was not made by the extension.
    pub(super) fn held(&self) -> Result<&lunarlight_mail::Address, PhpException> {
        crate::http::held(self.0.as_ref())
    }
}

/// A mailbox: an address and the display name it is shown by, if any.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Mailbox")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Mailbox(pub(super) lunarlight_mail::Mailbox);

#[php_impl]
impl Mailbox {
    /// The most bytes of a display name.
    const MOST_NAME: usize = lunarlight_mail::MOST_NAME;

    /// `address` shown as `name`; a name of whitespace alone, or none,
    /// shows none.
    ///
    /// # Errors
    ///
    /// A `MailError` of `bad_name` where `name` is longer than `MOST_NAME`
    /// bytes or holds a character that would end a line, close a quoted
    /// string or stand for an address; an `Error` where the address was not
    /// made by the extension.
    pub fn __construct(name: Option<&str>, address: &Address) -> Result<Self, PhpException> {
        let address = address.held()?.clone();
        lunarlight_mail::Mailbox::new(name, address)
            .map(Self)
            .map_err(MailError::thrown)
    }

    /// The mailbox `text` writes, `local@domain` or `Name <local@domain>`,
    /// the name in double quotes or not, its address in ASCII alone. It
    /// reads one mailbox and no list, group or comment.
    ///
    /// # Errors
    ///
    /// A `MailError` of `control`, `empty`, `unaddressed` or `bad_name`, or
    /// why its address is none, as `Address::parse()` says.
    pub fn parse(text: &str) -> Result<Self, PhpException> {
        lunarlight_mail::Mailbox::parse(text)
            .map(Self)
            .map_err(MailError::thrown)
    }

    /// The mailbox `text` writes, its address read as
    /// `Address::parseUtf8()` reads one.
    ///
    /// # Errors
    ///
    /// As `parse()`.
    pub fn parse_utf8(text: &str) -> Result<Self, PhpException> {
        lunarlight_mail::Mailbox::parse_utf8(text)
            .map(Self)
            .map_err(MailError::thrown)
    }

    /// The display name, where it has one.
    #[php(getter)]
    pub fn get_name(&self) -> Option<String> {
        self.0.name().map(str::to_owned)
    }

    /// The address.
    #[php(getter)]
    pub fn get_address(&self) -> Address {
        Address(Some(self.0.address().clone()))
    }

    /// The mailbox as a person writes it, which `parse()` reads back:
    /// `Name <local@domain>`, or its address alone. A header writes it
    /// otherwise, quoted or encoded as its name needs.
    pub fn written(&self) -> String {
        self.0.written()
    }
}

/// A message's id (RFC 5322 §3.6.4): a dot-atom of ASCII, `@` and a host
/// name, written between angle brackets.
#[php_class]
#[php(name = "Lunarlight\\Mail\\MessageId")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct MessageId(pub(super) lunarlight_mail::MessageId);

#[php_impl]
impl MessageId {
    /// The most bytes of a message id between its angle brackets.
    const MOST_MESSAGE_ID: usize = lunarlight_mail::MOST_MESSAGE_ID;

    /// The id `left@domain`. Which `left` is unique is the caller's: a
    /// random value, or a key of what the message is about, at a domain
    /// the sender owns.
    ///
    /// # Errors
    ///
    /// A `MailError` of `bad_message_id` where it is no such id, or is
    /// longer than `MOST_MESSAGE_ID` bytes.
    pub fn __construct(left: &str, domain: &str) -> Result<Self, PhpException> {
        lunarlight_mail::MessageId::new(left, domain)
            .map(Self)
            .map_err(MailError::thrown)
    }

    /// The id `text` writes, with its angle brackets or without them.
    ///
    /// # Errors
    ///
    /// As the constructor's.
    pub fn parse(text: &str) -> Result<Self, PhpException> {
        lunarlight_mail::MessageId::parse(text)
            .map(Self)
            .map_err(MailError::thrown)
    }

    /// The id as written inside its angle brackets.
    #[php(getter)]
    pub fn get_id(&self) -> String {
        self.0.as_str().to_owned()
    }

    /// The id between its angle brackets, as a field writes it.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}
