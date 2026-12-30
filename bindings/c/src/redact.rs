//! The redactor, from rules written as JSON, and the parts of redact beside
//! it, over the bridge's `redact` module, whose doc writes the rules and
//! every answer.
//!
//! A redactor is made once and asked of every text, of a batch of texts at
//! once, of a value written as JSON, or of a stream of bytes. The gate, the
//! values learned while the process runs and the clock they are let go of
//! by are in [`learned`]. A value the rules know, one a gate looks for and
//! one the values learned keep is lent as a secret handle, which the JSON
//! names by its place among the handles of `secrets`, so no credential
//! crosses as text. What a redactor takes out of a text and the spellings
//! of a value are credentials too, and are handed back as handles.

pub mod learned;

use std::mem::MaybeUninit;

use lunarlight_bridge::redact::{self, Alike, Redactor, Stream};

use crate::abi::{
    Broken, LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, bytes, called, handed,
    handle, held, numbers, place, refused, secrets, text, told,
};
use crate::secret::{LunarlightSecret, LunarlightSecretList, LunarlightSecrets};

/// A redactor, made once from its rules and used for every text.
pub struct LunarlightRedactor(pub(crate) Redactor, Broken);

handle!(LunarlightRedactor(Redactor));

/// A chunked scrubber, which answers as the text does wherever its input
/// is cut.
pub struct LunarlightStream(Stream, Broken);

handle!(LunarlightStream(Stream));

/// Which values are held to their shape alone.
pub struct LunarlightAlike(Alike, Broken);

handle!(LunarlightAlike(Alike));

/// The names of the shapes that ship, in their order, as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_redact_standard(
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, redact::standard()?))
    })
}

/// Checks the shape written at `shape`, as a redactor made with it checks
/// it: `DONE` where it can be made.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_redact_check_shape(
    shape: *const u8,
    shape_len: usize,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        // SAFETY: the caller lends `shape_len` bytes at `shape`.
        let shape = unsafe { text(shape, shape_len) }?;
        redact::check_shape(shape)?;
        Ok(LunarlightStatus::Done)
    })
}

/// The redactor the rules written at `rules` describe, each value they
/// know or hand the one at its place among the handles of `secrets`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_redactor_new(
    rules: *const u8,
    rules_len: usize,
    secrets: LunarlightSecrets,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightRedactor>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `rules_len` bytes at `rules`.
        let rules = unsafe { text(rules, rules_len) }?;
        // SAFETY: the caller lends the handles `secrets` points to.
        let secrets = unsafe { self::secrets(secrets) }?;
        Ok(handed(
            out,
            LunarlightRedactor::of(Redactor::new(rules, &secrets)?),
        ))
    })
}

/// The text at `text` without what the rules match, and the report:
/// `{ "text", "report" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_redactor_text(
    redactor: Option<&LunarlightRedactor>,
    text: *const u8,
    text_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let redactor = held(redactor, "the redactor")?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        Ok(answered(out, redactor.0.text(text)))
    })
}

/// Each text of the JSON list at `texts`, as `lunarlight_redactor_text`
/// answers it, as a JSON list in the same order: a batch of log lines
/// redacted with one call.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_redactor_texts(
    redactor: Option<&LunarlightRedactor>,
    texts: *const u8,
    texts_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let redactor = held(redactor, "the redactor")?;
        // SAFETY: the caller lends `texts_len` bytes at `texts`.
        let texts = unsafe { text(texts, texts_len) }?;
        Ok(answered(out, redactor.0.texts(texts)?))
    })
}

/// What `lunarlight_redactor_text` takes out of the text at `text`, as a
/// list of secrets, in their order, which the host frees.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_redactor_taken(
    redactor: Option<&LunarlightRedactor>,
    text: *const u8,
    text_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightSecretList>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let redactor = held(redactor, "the redactor")?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        Ok(handed(
            out,
            LunarlightSecretList::of(redactor.0.taken(text)),
        ))
    })
}

/// Each secret the rules find in the text at `text`, as a JSON list of
/// `{ "rule", "offset", "line" }`, in the order they stand: the rule that
/// found it, the byte it starts at and the line that is on, from 1, and
/// nothing of the secret.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_redactor_scan(
    redactor: Option<&LunarlightRedactor>,
    text: *const u8,
    text_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let redactor = held(redactor, "the redactor")?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        Ok(answered(out, redactor.0.scan(text)))
    })
}

/// The JSON value at `value` without what the rules match, and the report:
/// `{ "value", "report" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_redactor_value(
    redactor: Option<&LunarlightRedactor>,
    value: *const u8,
    value_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let redactor = held(redactor, "the redactor")?;
        // SAFETY: the caller lends `value_len` bytes at `value`.
        let value = unsafe { text(value, value_len) }?;
        Ok(answered(out, redactor.0.value(value)?))
    })
}

/// A stream of the redactor, which reads lines of up to the number at
/// `longest_line` bytes whole, where that is not null.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_redactor_stream(
    redactor: Option<&LunarlightRedactor>,
    longest_line: Option<&usize>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightStream>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let redactor = held(redactor, "the redactor")?;
        let stream = redactor.0.stream(longest_line.copied());
        Ok(handed(out, LunarlightStream::of(stream)))
    })
}

/// Frees `redactor`. A null `redactor` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_redactor_free(redactor: Option<Box<LunarlightRedactor>>) {
    drop(redactor);
}

/// The redacted bytes of the piece at `piece` and those before it that no
/// later piece can change.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_stream_push(
    stream: Option<&mut LunarlightStream>,
    piece: *const u8,
    piece_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let mut stream = held(stream, "the stream")?;
        // SAFETY: the caller lends `piece_len` bytes at `piece`.
        let piece = unsafe { bytes(piece, piece_len) }?;
        Ok(answered(out, stream.0.push(piece)))
    })
}

/// The rest of the redacted bytes.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_stream_finish(
    stream: Option<&mut LunarlightStream>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let mut stream = held(stream, "the stream")?;
        Ok(answered(out, stream.0.finish()))
    })
}

/// What was removed so far, by rule, as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_stream_report(
    stream: Option<&LunarlightStream>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let stream = held(stream, "the stream")?;
        Ok(answered(out, stream.0.report()))
    })
}

/// Frees `stream`. A null `stream` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_stream_free(stream: Option<Box<LunarlightStream>>) {
    drop(stream);
}

/// Every value held to itself, but a UUID where `uuids`, a text of each
/// number of hexadecimal digits of the `hex_len` at `hex`, and an RFC 3339
/// moment where `moments`, each to its shape.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function,
/// and `hex` is where a number of four bytes may start.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_alike_new(
    uuids: bool,
    hex: *const u32,
    hex_len: usize,
    moments: bool,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightAlike>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `hex_len` numbers at `hex`.
        let hex = unsafe { numbers(hex, hex_len) }?;
        Ok(handed(
            out,
            LunarlightAlike::of(Alike::new(uuids, hex, moments)),
        ))
    })
}

/// The pointers of the first difference of the JSON at `taken` from the
/// JSON at `held`, as a JSON list, or `null` where they are alike.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_alike_difference(
    alike: Option<&LunarlightAlike>,
    held: *const u8,
    held_len: usize,
    taken: *const u8,
    taken_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let alike = self::held(alike, "the alike handle")?;
        // SAFETY: the caller lends `held_len` bytes at `held`.
        let held = unsafe { text(held, held_len) }?;
        // SAFETY: the caller lends `taken_len` bytes at `taken`.
        let taken = unsafe { text(taken, taken_len) }?;
        Ok(answered(out, alike.0.difference(held, taken)?))
    })
}

/// Frees `alike`. A null `alike` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_alike_free(alike: Option<Box<LunarlightAlike>>) {
    drop(alike);
}

/// The secret `value` in the spelling named at `spelling`, as a secret
/// under its name, which the host frees.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_redact_spelled(
    spelling: *const u8,
    spelling_len: usize,
    value: Option<&LunarlightSecret>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightSecret>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let value = held(value, "the value")?;
        // SAFETY: the caller lends `spelling_len` bytes at `spelling`.
        let spelling = unsafe { text(spelling, spelling_len) }?;
        let spelled = redact::spelled(spelling, &value.0)?;
        Ok(handed(out, LunarlightSecret::of(spelled)))
    })
}

/// The secret `value` in every spelling, each text once, and each also in
/// lower case and in upper case where `either_case`, as a list of secrets
/// under its name, which the host frees.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_redact_spellings(
    value: Option<&LunarlightSecret>,
    either_case: bool,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightSecretList>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let value = held(value, "the value")?;
        let spelled = redact::spellings(&value.0, either_case)?;
        Ok(handed(out, LunarlightSecretList::of(spelled)))
    })
}

/// Whether one of the keys written at `keys`, as the keys of rules are, is
/// the text at `name`: whether that name alone says that what is under it is
/// to be removed.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_redact_holds(
    keys: *const u8,
    keys_len: usize,
    name: *const u8,
    name_len: usize,
    out: Option<&mut MaybeUninit<bool>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `keys_len` bytes at `keys`.
        let keys = unsafe { text(keys, keys_len) }?;
        // SAFETY: the caller lends `name_len` bytes at `name`.
        let name = unsafe { text(name, name_len) }?;
        Ok(told(out, redact::holds(keys, name)?))
    })
}

/// Whether the bytes at `name` are plainly the name of a secret and no
/// secret, one a redactor leaves as a reference: words of capitals, each with
/// digits after it or none, or of digits alone, joined by `_`, beginning with
/// a capital. Bytes that are not UTF-8 are none.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_redact_is_reference(
    name: *const u8,
    name_len: usize,
    out: Option<&mut MaybeUninit<bool>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `name_len` bytes at `name`.
        let name = unsafe { bytes(name, name_len) }?;
        Ok(told(out, redact::is_reference(name)))
    })
}

/// The refusal of the kind named at `kind` about what the JSON at `about`
/// describes, as the engine tells it, written into `refusal`, for a host
/// that makes one itself.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_redact_refused(
    kind: *const u8,
    kind_len: usize,
    about: *const u8,
    about_len: usize,
    refusal: Option<&mut MaybeUninit<LunarlightFailure>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    // SAFETY: the caller lends `kind_len` bytes at `kind` and `about_len`
    // at `about`, as `refused` asks.
    unsafe {
        refused(
            (kind, kind_len),
            (about, about_len),
            refusal,
            failure,
            redact::refused,
        )
    }
}
