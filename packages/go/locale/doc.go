// Package locale reads language tags (RFC 5646), the ranges someone asks
// for (RFC 4647), Accept-Language (RFC 9110), and how systems spell a
// language their own way, with the engine of the Rust crate
// lunarlight-locale.
//
// A [Tag] and a [Range] are read from their text, which may be any bytes,
// as a header or a file hands them over: their length first, and then that
// they are UTF-8. A refusal is a [*TagError] of the engine's kind, with the
// part of the tag it is refused for where it names one. A choice among the
// available tags, [Lookup], [Filter] and [AcceptLanguage.Lookup], answers
// with the very tags it was handed.
//
// [Tag.Addressing] is the words a language addresses its reader with,
// formally and informally, and [Tag.AddressMarks] those a text has.
package locale
