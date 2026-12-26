//! Reading, checking and writing translated messages, and gettext's
//! `Plural-Forms`, over the bridge's `messageformat` module, whose doc
//! writes every request and answer.
//!
//! A message is written with a request, and asks the host for each call of
//! an application's own function the request names, through the question
//! loop: `lunarlight_message_format` answers `ASKS` with a task where it
//! asks, and `lunarlight_task_answer` takes the task on.

use std::mem::MaybeUninit;

use lunarlight_bridge::messageformat::{self, Message, PluralForms, PluralRules};

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, LunarlightStr, answered, called, handed,
    held, place, text, told,
};
use crate::task::{self, LunarlightTask};

/// A message that was read, and has nothing wrong with it.
pub struct LunarlightMessage(Message);

/// The plural rules of a locale, cardinal (`1 file`) or ordinal (`1st`).
pub struct LunarlightPluralRules(PluralRules);

/// What a `Plural-Forms` field says.
pub struct LunarlightPluralForms(PluralForms);

/// The number the text at `number` writes, as MF2 writes one, written as
/// the engine writes it.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_messageformat_number(
    number: *const u8,
    number_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `number_len` bytes at `number`.
        let number = unsafe { text(number, number_len) }?;
        Ok(answered(out, messageformat::number(number)?))
    })
}

/// Whether the text at `kind` names an error an application's function may
/// answer with.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_messageformat_is_function_error(
    kind: *const u8,
    kind_len: usize,
    out: Option<&mut MaybeUninit<bool>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `kind_len` bytes at `kind`.
        let kind = unsafe { text(kind, kind_len) }?;
        Ok(told(out, messageformat::is_function_error(kind)))
    })
}

/// The message the text at `text` writes, in the syntax named at `syntax`,
/// written as a pseudo-localised message in the same syntax, as the JSON at
/// `options` asks: a preset by its name, or accents, share, open and close.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_messageformat_pseudo(
    text: *const u8,
    text_len: usize,
    syntax: *const u8,
    syntax_len: usize,
    options: *const u8,
    options_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        // SAFETY: the caller lends `syntax_len` bytes at `syntax`.
        let syntax = unsafe { self::text(syntax, syntax_len) }?;
        // SAFETY: the caller lends `options_len` bytes at `options`.
        let options = unsafe { self::text(options, options_len) }?;
        Ok(answered(out, messageformat::pseudo(text, syntax, options)?))
    })
}

/// The plain message of Laravel the text at `text` writes, written as a
/// pseudo-localised one, as the JSON at `options` asks: a preset by its
/// name, or accents, share, open and close.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_messageformat_pseudo_laravel(
    text: *const u8,
    text_len: usize,
    options: *const u8,
    options_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        // SAFETY: the caller lends `options_len` bytes at `options`.
        let options = unsafe { self::text(options, options_len) }?;
        Ok(answered(out, messageformat::pseudo_laravel(text, options)?))
    })
}

/// The message the text at `text` writes, in the syntax named at `syntax`:
/// `mf1` or `mf2`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_message_parse(
    text: *const u8,
    text_len: usize,
    syntax: *const u8,
    syntax_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightMessage>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        // SAFETY: the caller lends `syntax_len` bytes at `syntax`.
        let syntax = unsafe { self::text(syntax, syntax_len) }?;
        Ok(handed(
            out,
            LunarlightMessage(Message::parse(text, syntax)?),
        ))
    })
}

/// Its arguments, by name, as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_message_arguments(
    message: Option<&LunarlightMessage>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(message, "the message")?.0.arguments()))
    })
}

/// What someone should look at in it, written for the locale at `locale`,
/// as a JSON list of findings.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_message_check(
    message: Option<&LunarlightMessage>,
    locale: *const u8,
    locale_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let message = held(message, "the message")?;
        // SAFETY: the caller lends `locale_len` bytes at `locale`.
        let locale = unsafe { text(locale, locale_len) }?;
        Ok(answered(out, message.0.check(locale)?))
    })
}

/// What someone should look at in it, as a translation of `source`, as a
/// JSON list of findings.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_message_compare(
    message: Option<&LunarlightMessage>,
    source: Option<&LunarlightMessage>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let message = held(message, "the message")?;
        let source = held(source, "the source")?;
        Ok(answered(out, message.0.compare(&source.0)))
    })
}

/// The message written as the JSON at `request` asks: `DONE` with
/// `{ "text", "parts", "errors" }` written to `out`, or `ASKS` with the
/// task that waits for the host written to `task`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_message_format(
    message: Option<&LunarlightMessage>,
    request: *const u8,
    request_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    task: Option<&mut MaybeUninit<Option<Box<LunarlightTask>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let task = place(task)?;
        let message = held(message, "the message")?;
        // SAFETY: the caller lends `request_len` bytes at `request`.
        let request = unsafe { text(request, request_len) }?;
        task::stepped(out, task, || message.0.format(request))
    })
}

/// Frees `message`. A null `message` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_message_free(message: Option<Box<LunarlightMessage>>) {
    drop(message);
}

/// The rules by which the locale at `locale` counts.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_plural_rules_cardinal(
    locale: *const u8,
    locale_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightPluralRules>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `locale_len` bytes at `locale`.
        let locale = unsafe { text(locale, locale_len) }?;
        Ok(handed(
            out,
            LunarlightPluralRules(PluralRules::cardinal(locale)?),
        ))
    })
}

/// The rules by which the locale at `locale` orders.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_plural_rules_ordinal(
    locale: *const u8,
    locale_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightPluralRules>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `locale_len` bytes at `locale`.
        let locale = unsafe { text(locale, locale_len) }?;
        Ok(handed(
            out,
            LunarlightPluralRules(PluralRules::ordinal(locale)?),
        ))
    })
}

/// The category of the number the text at `number` writes as MF2 writes
/// one, such as `one` or `other`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_plural_rules_category(
    rules: Option<&LunarlightPluralRules>,
    number: *const u8,
    number_len: usize,
    out: Option<&mut MaybeUninit<LunarlightStr>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let rules = held(rules, "the rules handle")?;
        // SAFETY: the caller lends `number_len` bytes at `number`.
        let number = unsafe { text(number, number_len) }?;
        Ok(told(out, LunarlightStr::of(rules.0.category(number)?)))
    })
}

/// Its categories, each with the rule that chooses it, by name, as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_plural_rules_categories(
    rules: Option<&LunarlightPluralRules>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(
            out,
            held(rules, "the rules handle")?.0.categories(),
        ))
    })
}

/// CLDR's samples of the numbers each category is for, by name, as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_plural_rules_samples(
    rules: Option<&LunarlightPluralRules>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(rules, "the rules handle")?.0.samples()))
    })
}

/// Frees `rules`. A null `rules` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_plural_rules_free(rules: Option<Box<LunarlightPluralRules>>) {
    drop(rules);
}

/// The value of a `Plural-Forms` field at `value`, `nplurals=N;
/// plural=EXPR;`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_plural_forms_parse(
    value: *const u8,
    value_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightPluralForms>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `value_len` bytes at `value`.
        let value = unsafe { text(value, value_len) }?;
        Ok(handed(
            out,
            LunarlightPluralForms(PluralForms::parse(value)?),
        ))
    })
}

/// The `Plural-Forms` of the PO header at `header`, or a null handle where
/// it has none.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_plural_forms_from_header(
    header: *const u8,
    header_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightPluralForms>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `header_len` bytes at `header`.
        let header = unsafe { text(header, header_len) }?;
        let found = PluralForms::from_header(header)?;
        Ok(told(
            out,
            found.map(|forms| Box::new(LunarlightPluralForms(forms))),
        ))
    })
}

/// How many forms the language has.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_plural_forms_nplurals(
    forms: Option<&LunarlightPluralForms>,
    out: Option<&mut MaybeUninit<usize>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(told(out, held(forms, "the forms handle")?.0.nplurals()))
    })
}

/// The value of the expression for the count at `count`, both in decimal.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_plural_forms_evaluate(
    forms: Option<&LunarlightPluralForms>,
    count: *const u8,
    count_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let forms = held(forms, "the forms handle")?;
        // SAFETY: the caller lends `count_len` bytes at `count`.
        let count = unsafe { text(count, count_len) }?;
        Ok(answered(out, forms.0.evaluate(count)?))
    })
}

/// The form gettext takes for the count at `count`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_plural_forms_form(
    forms: Option<&LunarlightPluralForms>,
    count: *const u8,
    count_len: usize,
    out: Option<&mut MaybeUninit<usize>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let forms = held(forms, "the forms handle")?;
        // SAFETY: the caller lends `count_len` bytes at `count`.
        let count = unsafe { text(count, count_len) }?;
        Ok(told(out, forms.0.form(count)?))
    })
}

/// How the forms go with the cardinal categories CLDR gives the locale at
/// `locale`, as JSON.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_plural_forms_categories(
    forms: Option<&LunarlightPluralForms>,
    locale: *const u8,
    locale_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let forms = held(forms, "the forms handle")?;
        // SAFETY: the caller lends `locale_len` bytes at `locale`.
        let locale = unsafe { text(locale, locale_len) }?;
        Ok(answered(out, forms.0.categories(locale)?))
    })
}

/// The field as it is written back: `nplurals=N; plural=EXPR;`.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_plural_forms_written(
    forms: Option<&LunarlightPluralForms>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(forms, "the forms handle")?.0.written()))
    })
}

/// Frees `forms`. A null `forms` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_plural_forms_free(forms: Option<Box<LunarlightPluralForms>>) {
    drop(forms);
}
