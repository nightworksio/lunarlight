// Package redact removes credentials from text, JSON and streams, with the
// engine of the Rust crate lunarlight-redact.
//
// Three kinds of rule work together in a [Redactor]: by key, by shape and
// by known value. Four promises hold for every one of them: the rules read
// the text as it arrived; redacting twice is redacting once, as a marker
// already in the text is a wall no rule reads into or across; a [Stream]
// answers as [Redactor.Text] does, wherever its input was cut; and twice
// the text is twice the work, whatever is in it.
//
// Beside the redactor are [Gate], which checks a text once more for the
// secrets the caller holds before it is written and hands back a [Checked]
// text; [Spellings], a known value as Base64 writes it, where the redactor
// reads a URL's, a form's and JSON's escapes itself; [Learned], the values learned while the process runs,
// each held until it can no longer be valid; and [Alike], whether a
// recorded value holds what is taken again, where a service makes some
// values afresh on every run.
//
// Every answer is the engine's, so it is the answer of the Rust crate and
// of every other language's package to the cases of vectors/redact/.
package redact
