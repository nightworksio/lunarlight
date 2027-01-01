package secret

import "strings"

// What a percent-encoded text stands for. A rule of an address asks for
// ASCII alone, a `/`, a `:`, an `@` or the letters of a key, and each may be
// written as an escape, as `bot<id>%3A<token>` is. So a rule reads what the
// text stands for, and what it withholds is found again in the text as it is
// written.

// escapeLength is the length of an escape.
const escapeLength = len("%3A")

// hexValue is the value of a hexadecimal digit.
func hexValue(digit byte) byte {
	switch {
	case digit <= '9':
		return digit - '0'
	case digit <= 'F':
		return digit - 'A' + 10
	default:
		return digit - 'a' + 10
	}
}

// escape is the ASCII character the escape text opens with stands for, and
// whether it opens with one. A byte past ASCII is a part of a character, and
// stays an escape.
func escape(text string) (byte, bool) {
	if len(text) < escapeLength || text[0] != '%' || text[1] < '0' || text[1] > '7' || !isHex(text[2]) {
		return 0, false
	}
	return hexValue(text[1])<<4 | hexValue(text[2]), true
}

// standsFor is what text stands for: each percent-encoded ASCII character as
// the character, once, so `%253A` is `%3A`.
func standsFor(text string) string {
	if !strings.Contains(text, "%") {
		return text
	}
	var read strings.Builder
	for rest := text; rest != ""; {
		character, length := rest[0], 1
		if escaped, ok := escape(rest); ok {
			character, length = escaped, escapeLength
		}
		read.WriteByte(character)
		rest = rest[length:]
	}
	return read.String()
}

// parted is text, which was read, with a space for each byte past ASCII that
// is written as an escape: it is a part of a letter, as in
// `Universit%C3%A9`, and its digits are none of the text's.
func parted(text string) string {
	var shown strings.Builder
	for rest := text; rest != ""; {
		character, length := rest[0], 1
		if len(rest) >= escapeLength && rest[0] == '%' && isHex(rest[1]) && rest[1] > '7' && isHex(rest[2]) {
			character, length = ' ', escapeLength
		}
		shown.WriteByte(character)
		rest = rest[length:]
	}
	return shown.String()
}

// writtenAt is where in text the byte stands that is readAt past the one at
// at, in what the text stands for.
func writtenAt(text string, readAt, at int) int {
	for range readAt {
		if _, ok := escape(text[at:]); ok {
			at += escapeLength
		} else {
			at++
		}
	}
	return at
}
