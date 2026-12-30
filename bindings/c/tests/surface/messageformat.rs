//! The bridge's `messageformat` module, through the C ABI.

use lunarlight_c::messageformat::pseudo::{
    lunarlight_messageformat_pseudo, lunarlight_messageformat_pseudo_keeping,
    lunarlight_messageformat_pseudo_laravel, lunarlight_messageformat_pseudo_laravel_keeping,
    lunarlight_messageformat_pseudo_write_keeping,
};
use lunarlight_c::messageformat::{
    LunarlightMessage, LunarlightPluralForms, LunarlightPluralRules, lunarlight_message_arguments,
    lunarlight_message_check, lunarlight_message_compare, lunarlight_message_format,
    lunarlight_message_free, lunarlight_message_parse, lunarlight_plural_forms_categories,
    lunarlight_plural_forms_evaluate, lunarlight_plural_forms_form, lunarlight_plural_forms_free,
    lunarlight_plural_forms_from_header, lunarlight_plural_forms_parse,
    lunarlight_plural_forms_written, lunarlight_plural_rules_cardinal,
    lunarlight_plural_rules_category, lunarlight_plural_rules_free,
    lunarlight_plural_rules_ordinal, lunarlight_plural_rules_samples,
};

use super::{Failure, Owned, Step, called, kept, stepped, text};

/// A message written as a pseudo-localised one, as the JSON `options` ask.
pub fn pseudo(text: &str, syntax: &str, options: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: all three are lent for the call.
        unsafe {
            lunarlight_messageformat_pseudo(
                text.as_ptr(),
                text.len(),
                syntax.as_ptr(),
                syntax.len(),
                options.as_ptr(),
                options.len(),
                out,
                failure,
            )
        }
    })
    .map(self::text)
}

/// A plain message of Laravel written as a pseudo-localised one, as the
/// JSON `options` ask.
pub fn pseudo_laravel(text: &str, options: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: both are lent for the call.
        unsafe {
            lunarlight_messageformat_pseudo_laravel(
                text.as_ptr(),
                text.len(),
                options.as_ptr(),
                options.len(),
                out,
                failure,
            )
        }
    })
    .map(self::text)
}

/// A text written as a pseudo-localised one around the ranges the JSON
/// `keep` writes, as the JSON `options` ask.
pub fn pseudo_keeping(text: &str, keep: &str, options: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: all three are lent for the call.
        unsafe {
            lunarlight_messageformat_pseudo_keeping(
                text.as_ptr(),
                text.len(),
                keep.as_ptr(),
                keep.len(),
                options.as_ptr(),
                options.len(),
                out,
                failure,
            )
        }
    })
    .map(self::text)
}

/// A message written as a pseudo-localised one around the ranges the JSON
/// `keep` writes, as the JSON `options` ask.
pub fn pseudo_write_keeping(
    text: &str,
    syntax: &str,
    keep: &str,
    options: &str,
) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: all four are lent for the call.
        unsafe {
            lunarlight_messageformat_pseudo_write_keeping(
                text.as_ptr(),
                text.len(),
                syntax.as_ptr(),
                syntax.len(),
                keep.as_ptr(),
                keep.len(),
                options.as_ptr(),
                options.len(),
                out,
                failure,
            )
        }
    })
    .map(self::text)
}

/// A plain message of Laravel written as a pseudo-localised one around the
/// ranges the JSON `keep` writes, as the JSON `options` ask.
pub fn pseudo_laravel_keeping(text: &str, keep: &str, options: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: all three are lent for the call.
        unsafe {
            lunarlight_messageformat_pseudo_laravel_keeping(
                text.as_ptr(),
                text.len(),
                keep.as_ptr(),
                keep.len(),
                options.as_ptr(),
                options.len(),
                out,
                failure,
            )
        }
    })
    .map(self::text)
}

/// A message that was read.
pub struct Message(pub Owned<LunarlightMessage>);

impl Message {
    pub fn parse(text: &str, syntax: &str) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: both are lent for the call.
            unsafe {
                lunarlight_message_parse(
                    text.as_ptr(),
                    text.len(),
                    syntax.as_ptr(),
                    syntax.len(),
                    out,
                    failure,
                )
            }
        })
        .map(|made| Self(Owned::new(made, lunarlight_message_free)))
    }

    pub fn arguments(&self) -> String {
        text(
            called(|out, failure| lunarlight_message_arguments(self.0.lent(), out, failure))
                .unwrap(),
        )
    }

    pub fn check(&self, locale: &str) -> Result<String, Failure> {
        called(|out, failure| {
            // SAFETY: the locale is lent for the call.
            unsafe {
                lunarlight_message_check(self.0.lent(), locale.as_ptr(), locale.len(), out, failure)
            }
        })
        .map(text)
    }

    pub fn compare(&self, source: &Self) -> String {
        let compared = called(|out, failure| {
            lunarlight_message_compare(self.0.lent(), source.0.lent(), out, failure)
        });
        text(compared.unwrap())
    }

    pub fn format(&self, request: &str) -> Step<String> {
        stepped(
            |out, task, failure| {
                // SAFETY: the request is lent for the call.
                unsafe {
                    lunarlight_message_format(
                        self.0.lent(),
                        request.as_ptr(),
                        request.len(),
                        out,
                        task,
                        failure,
                    )
                }
            },
            |answer| answer,
        )
    }
}

/// The plural rules of a locale.
pub struct PluralRules(pub Owned<LunarlightPluralRules>);

impl PluralRules {
    pub fn cardinal(locale: &str) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: the locale is lent for the call.
            unsafe { lunarlight_plural_rules_cardinal(locale.as_ptr(), locale.len(), out, failure) }
        })
        .map(|made| Self(Owned::new(made, lunarlight_plural_rules_free)))
    }

    pub fn ordinal(locale: &str) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: the locale is lent for the call.
            unsafe { lunarlight_plural_rules_ordinal(locale.as_ptr(), locale.len(), out, failure) }
        })
        .map(|made| Self(Owned::new(made, lunarlight_plural_rules_free)))
    }

    pub fn category(&self, number: &str) -> Result<&'static str, Failure> {
        called(|out, failure| {
            // SAFETY: the number is lent for the call.
            unsafe {
                lunarlight_plural_rules_category(
                    self.0.lent(),
                    number.as_ptr(),
                    number.len(),
                    out,
                    failure,
                )
            }
        })
        .map(kept)
    }

    pub fn samples(&self) -> String {
        text(
            called(|out, failure| lunarlight_plural_rules_samples(self.0.lent(), out, failure))
                .unwrap(),
        )
    }
}

/// What a `Plural-Forms` field says.
pub struct PluralForms(pub Owned<LunarlightPluralForms>);

impl PluralForms {
    pub fn parse(value: &str) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: the value is lent for the call.
            unsafe { lunarlight_plural_forms_parse(value.as_ptr(), value.len(), out, failure) }
        })
        .map(|made| Self(Owned::new(made, lunarlight_plural_forms_free)))
    }

    pub fn from_header(header: &str) -> Result<Option<Self>, Failure> {
        let found = called(|out, failure| {
            // SAFETY: the header is lent for the call.
            unsafe {
                lunarlight_plural_forms_from_header(header.as_ptr(), header.len(), out, failure)
            }
        })?;
        Ok(found.map(|forms| Self(Owned::new(Some(forms), lunarlight_plural_forms_free))))
    }

    pub fn evaluate(&self, count: &str) -> Result<String, Failure> {
        called(|out, failure| {
            // SAFETY: the count is lent for the call.
            unsafe {
                lunarlight_plural_forms_evaluate(
                    self.0.lent(),
                    count.as_ptr(),
                    count.len(),
                    out,
                    failure,
                )
            }
        })
        .map(text)
    }

    pub fn form(&self, count: &str) -> Result<usize, Failure> {
        called(|out, failure| {
            // SAFETY: the count is lent for the call.
            unsafe {
                lunarlight_plural_forms_form(
                    self.0.lent(),
                    count.as_ptr(),
                    count.len(),
                    out,
                    failure,
                )
            }
        })
    }

    pub fn categories(&self, locale: &str) -> Result<String, Failure> {
        called(|out, failure| {
            // SAFETY: the locale is lent for the call.
            unsafe {
                lunarlight_plural_forms_categories(
                    self.0.lent(),
                    locale.as_ptr(),
                    locale.len(),
                    out,
                    failure,
                )
            }
        })
        .map(text)
    }

    pub fn written(&self) -> String {
        text(
            called(|out, failure| lunarlight_plural_forms_written(self.0.lent(), out, failure))
                .unwrap(),
        )
    }
}
