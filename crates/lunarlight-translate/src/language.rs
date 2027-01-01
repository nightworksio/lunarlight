//! A language's tag written as each service names the language.
//!
//! The services name most languages by ISO 639, in their own case, and part
//! them by region or script where they translate the parts apart: English
//! and Portuguese by region at DeepL, Chinese by script at all of them,
//! Serbian and Mongolian by script at Azure. A tag that names a region or a
//! script the service does not part by is written as its language.
//!
//! Norwegian, `no`, is written as its Bokmål, `nb`, at DeepL, Azure and a
//! LibreTranslate server, whose models name it so and know no `no`.
//!
//! A tag that names no region where the service parts by one is read as
//! CLDR reads it: `en` is the United States' English and `pt` Brazil's
//! Portuguese, the locales CLDR's `en` and `pt` hold, and `zh` is written
//! in Simplified Chinese. A region is read by CLDR's parent locales: the
//! English of a region other than the United States and its territories
//! is `en-001`'s, which DeepL's British English is the nearest to, and
//! Spanish in the Americas is `es-419`'s.
//!
//! Which languages a service translates is not held here: each adds
//! languages between releases, and a LibreTranslate server translates
//! those its models were installed for. A language a service does not
//! translate is refused by the service, as
//! [`Kind::UnsupportedLanguage`](crate::Kind::UnsupportedLanguage) where
//! it says so.

use lunarlight_locale::Tag;

use crate::api::Service;

/// The regions whose English is the United States', as CLDR has their
/// locales inherit from `en`: the United States and its territories. Every
/// other region's English inherits from `en-001`.
pub const US_ENGLISH: [&str; 8] = ["US", "AS", "GU", "MH", "MP", "PR", "UM", "VI"];

/// The regions whose Portuguese is Brazil's, as CLDR has their locales
/// inherit from `pt`. Every other region's Portuguese inherits from
/// `pt-PT`.
pub const BRAZILIAN_PORTUGUESE: [&str; 1] = ["BR"];

/// The regions whose Spanish is Latin America's, as CLDR has their locales
/// inherit from `es-419`, and `419` itself.
pub const LATIN_AMERICAN_SPANISH: [&str; 23] = [
    "419", "AR", "BO", "BR", "BZ", "CL", "CO", "CR", "CU", "DO", "EC", "GT", "HN", "MX", "NI",
    "PA", "PE", "PR", "PY", "SV", "US", "UY", "VE",
];

/// Which way a code is written: DeepL names the language it translates
/// from by its language alone, and the one it translates to with its
/// region or script where it parts by one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    From,
    To,
}

/// `tag` as `service` names its language, the way `way` says. A tag that
/// names no language, which no [`Translate`](crate::Translate) holds, is
/// written as `und`.
///
/// The tag is read in its canonical form, so a deprecated one is asked for
/// by its successor: `iw` as `he` and `zh-yue` as `yue`. CLDR's own form
/// goes further and puts a language in the place of each it takes in, `fa`
/// for `prs` and `ku` for `kmr`, which a service translates apart, so of
/// that form only the script is read: the tag's own, or the likely one of
/// its language in its region.
pub(crate) fn code(service: Service, tag: &Tag, way: Way) -> String {
    let tag = tag.canonical();
    let language = match tag.language() {
        // Mandarin is what every service calls Chinese.
        Some("cmn") => "zh",
        Some(language) => language,
        None => "und",
    };
    let region = tag.region();
    // A tag CLDR knows nothing of has the script it names, if any.
    let likely = tag.maximize().unwrap_or_else(|_| tag.clone());
    let script = likely.script();
    let in_region = |regions: &[&str]| region.is_some_and(|region| regions.contains(&region));
    let traditional = script == Some("Hant");
    let american = region.is_none() || in_region(&US_ENGLISH);
    let portuguese = region.is_none() || in_region(&BRAZILIAN_PORTUGUESE);
    match (service, language) {
        (Service::DeepL, _) if way == Way::From => deepl_base(language),
        (Service::DeepL, "en") if american => "EN-US".to_owned(),
        (Service::DeepL, "en") => "EN-GB".to_owned(),
        (Service::DeepL, "pt") if portuguese => "PT-BR".to_owned(),
        (Service::DeepL, "pt") => "PT-PT".to_owned(),
        (Service::DeepL, "zh") if traditional => "ZH-HANT".to_owned(),
        (Service::DeepL, "zh") => "ZH-HANS".to_owned(),
        (Service::DeepL, "es") if in_region(&LATIN_AMERICAN_SPANISH) => "ES-419".to_owned(),
        (Service::DeepL, _) => deepl_base(language),
        (Service::Google | Service::GoogleBasic, "zh") if traditional => "zh-TW".to_owned(),
        (Service::Google | Service::GoogleBasic, "zh") => "zh-CN".to_owned(),
        (Service::Google | Service::GoogleBasic, "pt") if !portuguese => "pt-PT".to_owned(),
        (Service::Azure | Service::LibreTranslate, "zh") if traditional => "zh-Hant".to_owned(),
        (Service::Azure | Service::LibreTranslate, "zh") => "zh-Hans".to_owned(),
        (Service::Azure, "pt") if !portuguese => "pt-pt".to_owned(),
        (Service::Azure, "sr") if script == Some("Latn") => "sr-Latn".to_owned(),
        (Service::Azure, "sr") => "sr-Cyrl".to_owned(),
        (Service::Azure, "mn") if script == Some("Mong") => "mn-Mong".to_owned(),
        (Service::Azure, "mn") => "mn-Cyrl".to_owned(),
        (Service::Azure | Service::LibreTranslate, "no") => "nb".to_owned(),
        (Service::LibreTranslate, "pt") if region == Some("BR") => "pt-BR".to_owned(),
        (Service::Google | Service::GoogleBasic, "fr") if region == Some("CA") => {
            "fr-CA".to_owned()
        }
        (Service::Azure, "fr") if region == Some("CA") => "fr-ca".to_owned(),
        _ => language.to_owned(),
    }
}

/// `language` as DeepL names it with no region or script: in upper case,
/// Norwegian by its Bokmål.
fn deepl_base(language: &str) -> String {
    match language {
        "no" => "NB".to_owned(),
        _ => language.to_ascii_uppercase(),
    }
}

/// The language a service says it detected, read as a tag in any case
/// with `_` for `-`, as `lunarlight_locale` reads one; nothing where it
/// wrote what is not one.
pub(crate) fn detected(code: Option<&str>) -> Option<Tag> {
    let code = code.filter(|code| !code.is_empty())?;
    lunarlight_locale::Spelling::read_any(code)
        .ok()
        .map(|(tag, _)| tag)
        .filter(|tag| tag.language().is_some())
}

#[cfg(test)]
mod tests;
