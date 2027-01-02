package secret

import "strings"

// JWT is a JWT, as a pattern Go, Python, JavaScript, PCRE and Rust read
// alike: what may stand before it, then the token itself as the first
// group. The redact package takes it as its `jwt` shape, so a token is the
// same token to every reader.
//
// The header is a JSON object, which every JOSE library writes opening
// `{"`, so it starts `eyJ`, and names its algorithm, so it is fourteen
// characters at the least. A signed token is the header, a payload that
// starts `eyJ` too and a signature, which may be empty; an encrypted token
// is the header and four parts, the first of which may be empty, and is
// tried first. What stands before it is the start, a character base64url
// does not write, or an escape, `\n`, `\r`, `\t`, JSON's `\u0022` or a
// percent-encoded byte. A name may be glued to it by `_` or `-`: up to three
// words, each closed by one of the two, from where its run of base64url
// begins. It ends at its last part: a full stop after it is the sentence's.
const JWT = `(?:^|\\(?:[nrt]|u[0-9A-Fa-f]{4})|%[0-9A-Fa-f]{2}|[^A-Za-z0-9_-])` +
	`(?:[A-Za-z0-9]*[_-]){0,3}?` +
	`(eyJ[A-Za-z0-9_-]{11,}\.(?:[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+` +
	`|eyJ[A-Za-z0-9_-]*\.[A-Za-z0-9_-]*))`

// opening is how every token's header, and a signed token's payload, opens.
const opening = "eyJ"

// shortestHeader is the fewest characters a token's header is written in.
const shortestHeader = 14

// mostGlued is the most words, each closed by `_` or `-`, a token may be
// glued behind: the `{0,3}` of [JWT].
const mostGlued = 3

// isBase64URL answers whether base64url writes b.
func isBase64URL(b byte) bool {
	return asciiAlphanumeric(b) || b == '-' || b == '_'
}

// isHex answers whether b is a hexadecimal digit.
func isHex(b byte) bool {
	return '0' <= b && b <= '9' || 'a' <= b && b <= 'f' || 'A' <= b && b <= 'F'
}

// run is how many of the characters of text from at base64url writes.
func run(text string, at int) int {
	end := at
	for end < len(text) && isBase64URL(text[end]) {
		end++
	}
	return end - at
}

// dotAt answers whether text has a full stop at at.
func dotAt(text string, at int) bool {
	return at < len(text) && text[at] == '.'
}

// begins answers whether a token may begin at at: at the start, after a
// character base64url does not write, after an escape whose last
// characters are its own, or behind a name glued to it.
func begins(text string, at int) bool {
	if at == 0 {
		return true
	}
	before := text[at-1]
	if !isBase64URL(before) {
		return true
	}
	if before == '_' || before == '-' {
		return glued(text, at)
	}
	back := text[max(at-6, 0):at]
	escaped := strings.IndexByte("nrt", before) >= 0 && len(back) >= 2 && back[len(back)-2] == '\\'
	encoded := len(back) >= 3 && back[len(back)-3] == '%' && isHex(back[len(back)-2]) && isHex(before)
	jsonEscaped := len(back) == 6 && back[:2] == `\u` && isHex(back[2]) && isHex(back[3]) && isHex(back[4]) && isHex(before)
	return escaped || encoded || jsonEscaped
}

// glued answers whether what is glued in front of a token at at, back to
// where its run of base64url begins, is no more than mostGlued words, each
// closed by `_` or `-`. It looks no further back than the word past them.
func glued(text string, at int) bool {
	front := text[:at]
	for range mostGlued + 1 {
		joined := strings.TrimRight(front, asciiAlphanumerics)
		if !strings.HasSuffix(joined, "_") && !strings.HasSuffix(joined, "-") {
			return true
		}
		front = joined[:len(joined)-1]
	}
	return false
}

// token is where the token that starts at start ends, where one does: a
// header and then the four parts of an encrypted token or the payload and
// signature of a signed one.
func token(text string, start int) (int, bool) {
	header := run(text, start)
	if header < shortestHeader {
		return 0, false
	}
	at := start + header
	if !dotAt(text, at) {
		return 0, false
	}
	if end, ok := encrypted(text, at+1); ok {
		return end, true
	}
	return signed(text, at+1)
}

// encrypted is where an encrypted token's tag ends, from the encrypted key
// at at, empty or not, then three parts that are not empty.
func encrypted(text string, at int) (int, bool) {
	at += run(text, at)
	for range 3 {
		if !dotAt(text, at) {
			return 0, false
		}
		part := run(text, at+1)
		if part == 0 {
			return 0, false
		}
		at += 1 + part
	}
	return at, true
}

// signed is where a signed token's signature ends, from a payload at at
// that starts `eyJ`, a dot and a signature, empty or not.
func signed(text string, at int) (int, bool) {
	if !strings.HasPrefix(text[at:], opening) {
		return 0, false
	}
	at += run(text, at)
	if !dotAt(text, at) {
		return 0, false
	}
	return at + 1 + run(text, at+1), true
}

// jwtIn is what of text stands between start and the first JWT from there on,
// and what stands behind that token.
func jwtIn(text string, start int) (before, after string, found bool) {
	rest := text[start:]
	for {
		_, past, more := strings.Cut(rest, opening)
		if !more {
			return "", "", false
		}
		rest = past
		at := len(text) - len(past) - len(opening)
		if !begins(text, at) {
			continue
		}
		if end, ok := token(text, at); ok {
			jwt := text[at:end]
			return text[start:at], text[at:][len(jwt):], true
		}
		// No later start in the run is a token either: each reads to
		// where the run ends and finds the same after it. So the run is
		// read once.
		rest = past[run(past, 0):]
	}
}
