package secret

import (
	"slices"
	"strings"
	"unicode/utf8"
)

// The words of the rule for a setting's name, in their order: each
// function hands over a copy, so no caller changes the rule.
var (
	credentialWords = []string{"KEY", "PASS", "SECRET", "TOKEN", "PRIVATE", "CREDENTIAL", "BEARER"}
	accountWords    = []string{"AUTH", "USER", "SESSION", "COOKIE"}
	wholeWords      = []string{"SID", "PHPSESSID"}
	secretHeaders   = []string{"AUTHORIZATION", "PROXY-AUTHORIZATION", "COOKIE", "SET-COOKIE"}
)

// namingWords is the words that name a credential where a path segment holds
// one whole, beside the credential words and the endings.
var namingWords = []string{"PASSCODE", "PASSKEY"}

// keyNames is the names of a credential, whole: after a path's segment that
// names a credential, what is one of these is a name too, and anything else
// is the credential, though it ends in such a word.
var keyNames = []string{
	"access_key", "access_token", "api_key", "api_token", "auth_key", "auth_token", "bearer", "bearer_token",
	"client_key", "client_secret", "credential", "csrf_token", "device_token", "id_token", "key", "pass",
	"passcode", "passkey", "passphrase", "passwd", "password", "personal_access_token", "private", "private_key",
	"pwd", "refresh_token", "secret", "secret_key", "session_token", "signing_key", "token", "wachtwoord",
	"webhook_secret",
}

// commitWords is the path segments after which forty hexadecimal digits are a
// commit's hash. Anywhere else they are as likely a token, which several code
// hosts write so.
var commitWords = []string{
	"archive", "blame", "blob", "blobs", "check-runs", "commit", "commits", "compare", "diff", "patch", "raw", "rev",
	"revision", "revisions", "statuses", "tree", "trees",
}

// credentialEndings is what the name of a credential ends with, whatever it
// is for: `DB_PASSWORD`, `githubToken`, `RAILS_MASTER_KEY`. An ending and
// not a word within, so that `max_tokens` and `API_KEY_FILE` are none.
var credentialEndings = []string{
	"_password", "_passwd", "_pwd", "_wachtwoord", "_passphrase", "_secret", "_token", "_api_key", "_access_key",
	"_auth_key", "_private_key", "_secret_key", "_signing_key", "_session_id", "_encryption_key", "_master_key",
	"_hmac_key", "_license_key",
}

// The lists as they are compared, each spelled once.
var (
	plainNames        = spelled(keyNames, PlainName)
	raisedCommitWords = spelled(commitWords, upper)
	raisedEndings     = spelled(credentialEndings, func(ending string) string { return upper(PlainName(ending)) })
)

// spelled is each of names as spell writes it.
func spelled(names []string, spell func(string) string) []string {
	all := make([]string, 0, len(names))
	for _, name := range names {
		all = append(all, spell(name))
	}
	return all
}

// CredentialWords is the words that name a credential itself: a setting
// called by one is secret, and a path segment after one is the credential
// it names.
func CredentialWords() []string { return slices.Clone(credentialWords) }

// AccountWords is the words that name the account or the sign-in a
// credential belongs to: a setting called by one is secret too. A path
// segment after one is not withheld, because a path names accounts and
// sign-ins by their routes.
func AccountWords() []string { return slices.Clone(accountWords) }

// WholeWords is the names that are a credential only as a whole word, being
// too short to look for inside a longer one: `SID` is a session cookie,
// and `INSIDE` is not one. A word of a name is what stands between
// characters that are no ASCII letter or digit.
func WholeWords() []string { return slices.Clone(wholeWords) }

// SecretHeaders is the headers whose whole value is a credential, whatever
// it is written in: a scheme comes first and the credential second, and a
// cookie line is a list of pairs, so the rest of the line goes.
func SecretHeaders() []string { return slices.Clone(secretHeaders) }

// upper is text with its ASCII letters raised and every other character as
// it is: strings.ToUpper raises every letter, and `ß` into two.
func upper(text string) string {
	return strings.Map(func(r rune) rune {
		if 'a' <= r && r <= 'z' {
			return r - 'a' + 'A'
		}
		return r
	}, text)
}

// PlainName is name as a setting's name or a key is compared: in lower
// case, without the `_`, `-` and spaces that part its words, so `TO_KEN`,
// `to-ken` and `token` are one name.
func PlainName(name string) string {
	return strings.Map(func(r rune) rune {
		switch {
		case r == '_' || r == '-' || r == ' ':
			return -1
		case 'A' <= r && r <= 'Z':
			return r - 'A' + 'a'
		default:
			return r
		}
	}, name)
}

// asciiDigits is every ASCII digit, and asciiAlphanumerics every ASCII letter
// beside them.
const (
	asciiDigits        = "0123456789"
	asciiAlphanumerics = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz" + asciiDigits
)

// asciiAlphanumeric answers whether b is an ASCII letter or digit.
func asciiAlphanumeric(b byte) bool {
	return 'A' <= b && b <= 'Z' || 'a' <= b && b <= 'z' || '0' <= b && b <= '9'
}

// holdsACredentialWord answers whether segment holds one of the words that
// name a credential anywhere, read without its _, - and spaces.
func holdsACredentialWord(segment string) bool {
	joined := upper(PlainName(segment))
	return slices.ContainsFunc(credentialWords, func(word string) bool { return strings.Contains(joined, word) })
}

// IsSecret answers whether a setting's value must be withheld when
// configuration is shown: its name holds one of the credential or account
// words anywhere, read without its `_`, `-` and spaces, or one of the whole
// words as a word of its own, without regard to ASCII case.
func IsSecret(name string) bool {
	joined := upper(PlainName(name))
	for _, word := range slices.Concat(credentialWords, accountWords) {
		if strings.Contains(joined, word) {
			return true
		}
	}
	raised := upper(name)
	start := 0
	for at := 0; at <= len(raised); at++ {
		if at < len(raised) && asciiAlphanumeric(raised[at]) {
			continue
		}
		if slices.Contains(wholeWords, raised[start:at]) {
			return true
		}
		start = at + 1
	}
	return false
}

// hidesTheLine answers whether a name is a header whose whole value is a
// credential.
func hidesTheLine(name string) bool {
	return slices.Contains(secretHeaders, upper(name))
}

// readsAsName answers whether a run of text is written the way a setting
// is named: one word, of the characters names are built from.
func readsAsName(text string) bool {
	if text == "" {
		return false
	}
	for _, r := range text {
		if !isAlphanumeric(r) && r != '_' && r != '-' && r != '.' {
			return false
		}
	}
	return true
}

// namesAField answers whether a word reads as the name of a field rather
// than as a word in a sentence: it carries a separator, it shouts, or it
// changes case within itself. The marker words are ordinary English, and a
// clause that ends on one keeps its sentence.
func namesAField(word string) bool {
	first := true
	for _, r := range word {
		if !isAlphabetic(r) || !first && !isLowercase(r) {
			return true
		}
		first = false
	}
	return false
}

// readsAsSetting answers whether a name and what follows it read as a
// setting rather than as the front of a sentence. A credential's name, whole
// and in small letters, is one whatever follows it: `password: correct horse
// battery` is a passphrase, and nobody opens a sentence with a small letter.
func readsAsSetting(name, value string) bool {
	return namesAField(name) || len(words(value)) == 1 || isASmallKeyName(name)
}

// isASmallKeyName answers whether name is, whole, a credential's name and
// opens with a small letter.
func isASmallKeyName(name string) bool {
	first, _ := utf8.DecodeRuneInString(name)
	return isLowercase(first) && isAKeyName(name)
}

// namesAKey answers whether a path segment names a credential, so the
// segment after it is that credential: one of its words does, whole.
// `/keys/` and `/accessTokens/` do, while `/keyboard/` and `/monkey/` only
// hold the letters.
func namesAKey(segment string) bool {
	return slices.ContainsFunc(segmentWords(segment), func(word string) bool {
		raised := upper(word)
		return isCredential(raised) || isCredential(strings.TrimSuffix(raised, "S"))
	})
}

// isAKeyName answers whether text is, whole, the name of a credential,
// `access_token` or `API-Keys`, and not a text that holds such a word or ends
// in one: after a name, `my-secret-9f2` and `hunter2token` are the credential
// the name announced. A route's placeholder, `{key}`, is a name too.
func isAKeyName(text string) bool {
	if opened, ok := strings.CutPrefix(text, "{"); ok {
		if name, ok := strings.CutSuffix(opened, "}"); ok {
			text = name
		}
	}
	name := PlainName(text)
	one := strings.TrimSuffix(name, "s")
	return slices.Contains(plainNames, name) || slices.Contains(plainNames, one)
}

// namesACommit answers whether forty hexadecimal digits after segment are a
// commit's hash.
func namesACommit(segment string) bool {
	return slices.Contains(raisedCommitWords, upper(segment))
}

// isCredential answers whether word, in capitals, is a credential's name or
// ends with one.
func isCredential(word string) bool {
	return slices.Contains(credentialWords, word) || slices.Contains(namingWords, word) ||
		slices.ContainsFunc(raisedEndings, func(ending string) bool { return strings.HasSuffix(word, ending) })
}

// segmentWords is the words of a path segment, each written in one case or
// with a capital first: what stands between digits, separators and changes
// of case, so `APIKeys2` is `API` and `Keys`. A letter outside ASCII is part
// of a word, and has no case here.
func segmentWords(segment string) []string {
	var found []string
	for _, letters := range strings.FieldsFunc(segment, func(r rune) bool { return !isCapital(r) && !isSmall(r) }) {
		start := 0
		for at := 1; at < len(letters); at++ {
			if !isCapital(rune(letters[at])) {
				continue
			}
			// A capital opens a word after a letter that is none, and before
			// one: the last of several opens the next word.
			after := isSmall(rune(letters[at-1]))
			before := at+1 < len(letters) && isSmall(rune(letters[at+1]))
			if after || before {
				found = append(found, letters[start:at])
				start = at
			}
		}
		found = append(found, letters[start:])
	}
	return found
}

// isCapital answers whether a letter of a segment's word is a capital.
func isCapital(r rune) bool { return 'A' <= r && r <= 'Z' }

// isSmall answers whether a letter of a segment's word is no capital, as
// each byte of one past ASCII is.
func isSmall(r rune) bool { return 'a' <= r && r <= 'z' || r >= 0x80 }

// words is the words of text, between runs of white space as Unicode says.
func words(text string) []string {
	return strings.FieldsFunc(text, isWhite)
}

// trimmed is text without the white space at either end, as Unicode says.
func trimmed(text string) string {
	return strings.TrimFunc(text, isWhite)
}
