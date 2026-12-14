//! Reading, checking and writing translated messages, and gettext's
//! `Plural-Forms`, over the bridge's `messageformat` module, whose doc
//! writes every request and answer.
//!
//! A message is written with a request, and asks the host for each call of
//! an application's own function the request names, through the question
//! loop: `lunarlight_message_format` answers `ASKS` with a task where it
//! asks, and `lunarlight_message_task_answer` takes the task on.

use std::mem::MaybeUninit;

use lunarlight_bridge::messageformat::{self, Message, PluralForms, PluralRules};
use lunarlight_bridge::{Step, Task};

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, LunarlightStr, answered, called, handed,
    held, place, text, told,
};

/// A message that was read, and has nothing wrong with it.
pub struct LunarlightMessage(Message);

/// A message being written, which waits for the host to answer a call of
/// one of the application's functions.
pub struct LunarlightMessageTask(Task<String>);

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
        // SAFETY: the caller lends `number_len` bytes at `number`.
        let number = unsafe { text(number, number_len) }?;
        answered(out, messageformat::number(number)?)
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
        // SAFETY: the caller lends `kind_len` bytes at `kind`.
        let kind = unsafe { text(kind, kind_len) }?;
        told(out, messageformat::is_function_error(kind))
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
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        // SAFETY: the caller lends `syntax_len` bytes at `syntax`.
        let syntax = unsafe { self::text(syntax, syntax_len) }?;
        handed(out, LunarlightMessage(Message::parse(text, syntax)?))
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
        answered(out, held(message, "the message")?.0.arguments())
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
        let message = held(message, "the message")?;
        // SAFETY: the caller lends `locale_len` bytes at `locale`.
        let locale = unsafe { text(locale, locale_len) }?;
        answered(out, message.0.check(locale)?)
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
        let message = held(message, "the message")?;
        let source = held(source, "the source")?;
        answered(out, message.0.compare(&source.0))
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
    task: Option<&mut MaybeUninit<Option<Box<LunarlightMessageTask>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let message = held(message, "the message")?;
        // SAFETY: the caller lends `request_len` bytes at `request`.
        let request = unsafe { text(request, request_len) }?;
        stepped(out, task, || message.0.format(request))
    })
}

/// What `task` asks, as JSON, which lasts as long as the task.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_message_task_question(
    task: Option<&LunarlightMessageTask>,
    out: Option<&mut MaybeUninit<LunarlightStr>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        told(out, LunarlightStr::of(held(task, "the task")?.0.question()))
    })
}

/// Takes `task` on with the answer the JSON at `answer` writes, and answers
/// as `lunarlight_message_format` does. The task is taken whatever the
/// call comes to, and is not freed by the host after.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function,
/// and `task` is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_message_task_answer(
    task: Option<Box<LunarlightMessageTask>>,
    answer: *const u8,
    answer_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    next: Option<&mut MaybeUninit<Option<Box<LunarlightMessageTask>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let task = held(task, "the task")?;
        // SAFETY: the caller lends `answer_len` bytes at `answer`.
        let answer = unsafe { text(answer, answer_len) }?;
        stepped(out, next, || task.0.answer(answer))
    })
}

/// Frees `task`, which then asks nothing more. A null `task` is nothing to
/// free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_message_task_free(task: Option<Box<LunarlightMessageTask>>) {
    drop(task);
}

/// Frees `message`. A null `message` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_message_free(message: Option<Box<LunarlightMessage>>) {
    drop(message);
}

/// What the step `step` makes comes to: the text written to `out`, or the
/// task written to `task`.
fn stepped(
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    task: Option<&mut MaybeUninit<Option<Box<LunarlightMessageTask>>>>,
    step: impl FnOnce() -> Step<String>,
) -> Result<LunarlightStatus, lunarlight_bridge::Failure> {
    let (out, task) = (place(out)?, place(task)?);
    match step() {
        Step::Done(done) => answered(Some(out), done?),
        Step::Asks(asks) => {
            task.write(Some(Box::new(LunarlightMessageTask(asks))));
            Ok(LunarlightStatus::Asks)
        }
    }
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
        // SAFETY: the caller lends `locale_len` bytes at `locale`.
        let locale = unsafe { text(locale, locale_len) }?;
        handed(out, LunarlightPluralRules(PluralRules::cardinal(locale)?))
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
        // SAFETY: the caller lends `locale_len` bytes at `locale`.
        let locale = unsafe { text(locale, locale_len) }?;
        handed(out, LunarlightPluralRules(PluralRules::ordinal(locale)?))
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
        let rules = held(rules, "the rules handle")?;
        // SAFETY: the caller lends `number_len` bytes at `number`.
        let number = unsafe { text(number, number_len) }?;
        told(out, LunarlightStr::of(rules.0.category(number)?))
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
        answered(out, held(rules, "the rules handle")?.0.categories())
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
        answered(out, held(rules, "the rules handle")?.0.samples())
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
        // SAFETY: the caller lends `value_len` bytes at `value`.
        let value = unsafe { text(value, value_len) }?;
        handed(out, LunarlightPluralForms(PluralForms::parse(value)?))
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
        // SAFETY: the caller lends `header_len` bytes at `header`.
        let header = unsafe { text(header, header_len) }?;
        let found = PluralForms::from_header(header)?;
        told(
            out,
            found.map(|forms| Box::new(LunarlightPluralForms(forms))),
        )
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
        told(out, held(forms, "the forms handle")?.0.nplurals())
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
        let forms = held(forms, "the forms handle")?;
        // SAFETY: the caller lends `count_len` bytes at `count`.
        let count = unsafe { text(count, count_len) }?;
        answered(out, forms.0.evaluate(count)?)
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
        let forms = held(forms, "the forms handle")?;
        // SAFETY: the caller lends `count_len` bytes at `count`.
        let count = unsafe { text(count, count_len) }?;
        told(out, forms.0.form(count)?)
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
        let forms = held(forms, "the forms handle")?;
        // SAFETY: the caller lends `locale_len` bytes at `locale`.
        let locale = unsafe { text(locale, locale_len) }?;
        answered(out, forms.0.categories(locale)?)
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
        answered(out, held(forms, "the forms handle")?.0.written())
    })
}

/// Frees `forms`. A null `forms` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_plural_forms_free(forms: Option<Box<LunarlightPluralForms>>) {
    drop(forms);
}
