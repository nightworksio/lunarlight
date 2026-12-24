package secret

import "unicode"

// What Rust calls a character's classes, for the withholder to read a word
// by as the crate does: white space, alphabetic, lowercase and numeric are
// Unicode's properties there, as the crate lunarlight-unicode has them.
//
// The tables are the crate lunarlight-unicode's, at its one version of
// Unicode, in tables.go, which the crate's regenerate.py writes, and the
// package reads no other: the tables of Go's own unicode package are the
// Unicode of the Go that builds this, which may be another. So a word is
// read alike by every Go, and as the crate reads it. The tests hold every
// code point of each table to the ranges the crate writes into its
// tables.json.

// isWhite answers whether r is white space as Unicode's White_Space says,
// which Rust's char::is_whitespace reads.
func isWhite(r rune) bool {
	return unicode.Is(whiteSpace, r)
}

// isAlphabetic answers whether r is alphabetic as Unicode's derived
// property says: a letter, a letter number, or a mark that is a part of a
// letter, such as the vowel signs of the scripts of India.
func isAlphabetic(r rune) bool {
	return unicode.Is(alphabetic, r)
}

// isLowercase answers whether r is lowercase as Unicode's derived property
// says.
func isLowercase(r rune) bool {
	return unicode.Is(lowercase, r)
}

// isNumeric answers whether r is a number of any kind: `Nd`, `Nl` or `No`.
func isNumeric(r rune) bool {
	return unicode.Is(numeric, r)
}

// isAlphanumeric answers whether r is alphabetic or a number of any kind.
func isAlphanumeric(r rune) bool {
	return isAlphabetic(r) || isNumeric(r)
}
