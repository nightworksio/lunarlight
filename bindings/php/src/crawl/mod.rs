//! `Lunarlight\Crawl\…`: a site's robots.txt read as RFC 9309 reads it,
//! within bounds, and its sitemaps read and written, over the crate.
//!
//! A robots.txt is taken as the bytes it was fetched as, and read as UTF-8
//! with U+FFFD for what is not, as the crate reads a text; a sitemap is
//! taken as its bytes, which the crate refuses where they are not UTF-8.
//! Both are a site's public files, never a secret, so what is read of them
//! is shown as it is, and a refusal holds numbers at most.

mod error;
mod limits;
mod robots;
mod sitemap;

use ext_php_rs::builders::ModuleBuilder;

use crate::identity::Classes;

pub(crate) use error::{Reason, SitemapError, WriteError, WriteReason};
pub(crate) use limits::Limits;
pub(crate) use robots::{Agent, Availability, By, Grouping, Robots, Rule, Verdict};
pub(crate) use sitemap::{Entry, Sitemap};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Availability>()
        .enumeration::<Grouping>()
        .enumeration::<By>()
        .enumeration::<Reason>()
        .enumeration::<WriteReason>()
        .identity_class::<SitemapError>()
        .identity_class::<WriteError>()
        .identity_class::<Limits>()
        .identity_class::<Rule>()
        .identity_class::<Verdict>()
        .identity_class::<Agent>()
        .identity_class::<Robots>()
        .identity_class::<Entry>()
        .identity_class::<Sitemap>()
}
