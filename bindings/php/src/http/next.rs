//! `Lunarlight\Http\NextPage`: the next page a response names, its links
//! read as written, which a caller that judges a target itself follows or
//! refuses in its own words.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_http::Untaken as Why;

use super::refusal::Kind as _;
use super::{Untaken, WrittenLink, held, secret_text};
use crate::secret::SecretText;
use crate::thrown::made_by_factories;

/// The next page: its URL, resolved against the page and at its origin, or
/// the `next` link as it was written and why it is not taken. A URL is
/// held as a secret but for its origin, as a service signs the links it
/// pages with, and a dump shows why it is not taken and the origin alone.
/// Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\NextPage")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct NextPage(pub(crate) Option<lunarlight_http::NextPage>);

#[php_impl]
impl NextPage {
    /// Why the link is not taken, or `null` where it is.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_untaken(&self) -> Result<Option<Untaken>, PhpException> {
        Ok(self.why()?.and_then(|why| Untaken::of(why.kind())))
    }

    /// The origin a link not taken leads to, where it is elsewhere and at
    /// one: an origin holds no credential.
    ///
    /// # Errors
    ///
    /// As `untaken`.
    #[php(getter)]
    pub fn get_origin(&self) -> Result<Option<String>, PhpException> {
        Ok(match self.why()? {
            Some(Why::Elsewhere(origin)) => origin.clone(),
            _ => None,
        })
    }

    /// The next page's URL, or `null` where the link is not taken.
    ///
    /// # Errors
    ///
    /// As `untaken`.
    pub fn url(&self) -> Result<Option<SecretText>, PhpException> {
        Ok(match held(self.0.as_ref())? {
            lunarlight_http::NextPage::At(url) => Some(secret_text(url.clone())),
            lunarlight_http::NextPage::Untaken { .. } => None,
        })
    }

    /// The `next` link as it was written, or `null` where it is taken.
    ///
    /// # Errors
    ///
    /// As `untaken`.
    pub fn link(&self) -> Result<Option<WrittenLink>, PhpException> {
        Ok(match held(self.0.as_ref())? {
            lunarlight_http::NextPage::At(_) => None,
            lunarlight_http::NextPage::Untaken { link, .. } => {
                Some(WrittenLink(Some(link.clone())))
            }
        })
    }

    /// What a dump shows of it: why it is not taken and the origin it
    /// leads to, each `null` where it is taken.
    ///
    /// # Errors
    ///
    /// As `untaken`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("untaken", self.why()?.map(Why::kind))?;
        shown.insert("origin", self.get_origin()?)?;
        Ok(shown)
    }
}

impl NextPage {
    /// Why its link is not taken, or nothing where it is.
    ///
    /// # Errors
    ///
    /// As `untaken`.
    fn why(&self) -> Result<Option<&Why>, PhpException> {
        Ok(match held(self.0.as_ref())? {
            lunarlight_http::NextPage::At(_) => None,
            lunarlight_http::NextPage::Untaken { why, .. } => Some(why),
        })
    }
}
