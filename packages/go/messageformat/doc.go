// Package messageformat reads, checks and writes translated messages, in
// ICU MessageFormat (mf1) and MessageFormat 2 (mf2), CLDR's plural rules,
// and gettext's Plural-Forms, with the engine of the Rust crate
// lunarlight-messageformat.
//
// A [Message] is read once and then asked about: its arguments, what a
// translator should look at in it, and how it differs from its source. A
// [Formatter] writes it for a locale, with arguments, and asks the
// application's own functions, each a [MessageFunction], by their names. A
// place is the first byte of the message in UTF-8 and the one after the
// last, as in the vectors.
//
// A [Pseudo] writes a message as a pseudo-localised one of the same syntax.
package messageformat
