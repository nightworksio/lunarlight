package secret

import (
	"encoding/json"
	"fmt"
	"log/slog"
	"math"
	"slices"
	"strings"
)

// Keeping a credential out of anything an operator is shown.
//
// A service that fails while authenticating says so with the credential in
// hand, and that sentence becomes an error's detail, a condition and a
// notification. So the withholding happens at the one place every such
// sentence passes through, rather than at each place that makes one.
//
// Two shapes arrive here, told apart by shape. A settings line is a name, a
// separator and a value, and its name is one word with a value after it. A
// sentence has a colon in it because English does, and reading the front
// of a sentence as a name is how a diagnosis loses its diagnosis. So where
// there is a name to read, the name decides and withholding is the
// default; where there is none, only the narrow rules that read as
// configuration wherever they appear fire.
//
// A character is a code point, as Rust counts one, and white space is
// Unicode's, so a line is cut into words where the Rust crate cuts it.

// KeyLength is the shortest run that reads as a key where it stands as a
// path segment of its own: longer than any word or version a path is built
// from, and shorter than the keys services put there.
const KeyLength = 20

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
// does not write, or an escape, `\n`, `\r`, `\t` or a percent-encoded byte.
// It ends at its last part: a full stop after it is the sentence's.
const JWT = `(?:^|[^A-Za-z0-9_-]|\\[nrt]|%[0-9A-Fa-f]{2})` +
	`(eyJ[A-Za-z0-9_-]{11,}\.(?:[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+` +
	`|eyJ[A-Za-z0-9_-]*\.[A-Za-z0-9_-]*))`

// opening is how every token's header, and a signed token's payload, opens.
const opening = "eyJ"

// shortestHeader is the fewest characters a token's header is written in.
const shortestHeader = 14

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
// character base64url does not write, or after an escape whose last
// characters are its own.
func begins(text string, at int) bool {
	if at == 0 {
		return true
	}
	before := text[at-1]
	if !isBase64URL(before) {
		return true
	}
	back := text[max(at-3, 0):at]
	escaped := strings.IndexByte("nrt", before) >= 0 && len(back) >= 2 && back[len(back)-2] == '\\'
	encoded := len(back) == 3 && back[0] == '%' && isHex(back[1]) && isHex(before)
	return escaped || encoded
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

// jwtIn is where the first JWT in text at or after start is.
func jwtIn(text string, start int) (int, int, bool) {
	for from := start; from <= len(text); {
		found := strings.Index(text[from:], opening)
		if found < 0 {
			return 0, 0, false
		}
		at := from + found
		if begins(text, at) {
			if end, ok := token(text, at); ok {
				return at, end, true
			}
		}
		from = at + 1
	}
	return 0, 0, false
}

// Login is an address that carries a login in front of its host, such as
// `postgres://app:hunter2@db/app`. It is shown as the address with its
// login withheld, `postgres://[REDACTED]@db/app`, wherever Go shows a
// value, as a [Secret] is, and refuses every binary encoder. The login is
// kept in a Secret, where reflection does not reach it, and leaves only
// through [Login.ExposeLogin].
type Login struct {
	scheme string
	login  Secret
	rest   string
}

// Scheme is what stands before `://`.
func (l Login) Scheme() string { return l.scheme }

// Rest is the rest of the address, from the `@` that closes the login on.
func (l Login) Rest() string { return l.rest }

// ExposeLogin is the login, up to its closing `@`, for the code that uses
// it and nothing else.
func (l Login) ExposeLogin() string { return l.login.Expose() }

// Redacted is the address with its login withheld.
func (l Login) Redacted() string { return l.scheme + "://" + Redacted + l.rest }

// String is the address with its login withheld.
func (l Login) String() string { return l.Redacted() }

// GoString is the address with its login withheld.
func (l Login) GoString() string { return l.Redacted() }

// Format writes the address with its login withheld, for every verb.
func (l Login) Format(state fmt.State, _ rune) { shown(state, l.Redacted()) }

// MarshalJSON writes the address with its login withheld, as a JSON string.
func (l Login) MarshalJSON() ([]byte, error) { return json.Marshal(l.Redacted()) }

// MarshalText writes the address with its login withheld.
func (l Login) MarshalText() ([]byte, error) { return []byte(l.Redacted()), nil }

// LogValue is the address with its login withheld.
func (l Login) LogValue() slog.Value { return slog.StringValue(l.Redacted()) }

// MarshalBinary refuses, as a secret's does.
func (l Login) MarshalBinary() ([]byte, error) { return nil, errEncoded }

// GobEncode refuses, as a secret's does.
func (l Login) GobEncode() ([]byte, error) { return nil, errEncoded }

// indexOr is where in text the first character wanted takes is, or its
// length where there is none.
func indexOr(text string, wanted func(rune) bool) int {
	if at := strings.IndexFunc(text, wanted); at >= 0 {
		return at
	}
	return len(text)
}

// endsAuthority answers whether r ends an address's authority.
func endsAuthority(r rune) bool {
	return r == '/' || r == '?' || r == '#'
}

// allDigits answers whether every character of text is an ASCII digit.
func allDigits(text string) bool {
	for at := range len(text) {
		if text[at] < '0' || text[at] > '9' {
			return false
		}
	}
	return true
}

// loginEnds is where the login ends in what follows an address's `://`: at
// the `@` that closes it, or nothing where the address carries none.
//
// Where the authority holds no `@`, an authority of `<name>:<password>`
// followed in the same word by an `@` is a password cut short by a `/`,
// `?` or `#` it should have encoded, and the login runs to the last `@` in
// front of the host. An authority without a colon is a host, one whose
// colon is followed only by digits is a host and its port, and one that
// opens on `[` is an IPv6 address.
func loginEnds(rest string) (int, bool) {
	ends := indexOr(rest, endsAuthority)
	authority := rest[:ends]
	if closes := strings.LastIndexByte(authority, '@'); closes >= 0 {
		return closes, true
	}
	_, password, colon := strings.Cut(authority, ":")
	if !colon || strings.HasPrefix(authority, "[") || allDigits(password) {
		return 0, false
	}
	// The `@` has to stand in the same word and in front of any other
	// address.
	found := strings.IndexByte(rest[ends:], '@')
	if found < 0 {
		return 0, false
	}
	at := ends + found
	between := rest[ends:at]
	if strings.IndexFunc(between, isWhite) >= 0 || strings.Contains(between, "://") {
		return 0, false
	}
	// From there the host is read as an authority is, within the word.
	host := rest[at+1:]
	host = host[:indexOr(host, func(r rune) bool { return endsAuthority(r) || isWhite(r) })]
	more := strings.LastIndexByte(host, '@')
	if more < 0 {
		return at, true
	}
	return at + 1 + more, true
}

// LoginIn is where a URL carries a login in front of its host: what stands
// before `://`, the login, and the rest from its `@` on. It is read out of
// the authority alone, so an `@` in a path or a query is not mistaken for
// one, and at the last `@` in it, which is the one every client splits on.
func LoginIn(value string) (Login, bool) {
	scheme, rest, found := strings.Cut(value, "://")
	if !found {
		return Login{}, false
	}
	at, ok := loginEnds(rest)
	if !ok {
		return Login{}, false
	}
	return Login{scheme: scheme, login: New(rest[:at]), rest: rest[at:]}, true
}

// hasScheme answers whether url opens with a scheme and its ://, as a whole
// URL does.
func hasScheme(url string) bool {
	scheme, _, found := strings.Cut(url, "://")
	if !found || scheme == "" || !asciiAlphanumeric(scheme[0]) || '0' <= scheme[0] && scheme[0] <= '9' {
		return false
	}
	for at := range len(scheme) {
		if b := scheme[at]; !asciiAlphanumeric(b) && b != '+' && b != '-' && b != '.' {
			return false
		}
	}
	return true
}

// loginWithoutScheme is what follows the login of a URL written without its
// scheme, from its @ on, where it has one. A text that opens with a / is a
// path, whose @ is its own.
func loginWithoutScheme(url string) (string, bool) {
	address := url[:indexOr(url, func(r rune) bool { return r == '?' || r == '#' })]
	at := strings.LastIndexByte(address, '@')
	if at < 0 || strings.HasPrefix(url, "/") {
		return "", false
	}
	return url[at:], true
}

// nameAndGiven is a path segment's name, what opens the parameters it is
// given, and those: from the first ;, or ? that is percent-encoded, where a =
// stands somewhere after it. Without them the name is the whole segment and
// the rest is empty.
func nameAndGiven(segment string) (string, string, string) {
	for at := range len(segment) {
		length := 0
		if segment[at] == ';' {
			length = 1
		} else if at+3 <= len(segment) && strings.EqualFold(segment[at:at+3], "%3F") {
			length = 3
		}
		if length == 0 {
			continue
		}
		given := segment[at+length:]
		if strings.Contains(given, "=") || strings.Contains(given, "%3D") || strings.Contains(given, "%3d") {
			return segment[:at], segment[at : at+length], given
		}
		break
	}
	return segment, "", ""
}

// readsAsKey answers whether a path segment reads as a key: long, and of
// ASCII letters and digits alone and holding both, or [mixed].
func readsAsKey(segment string) bool {
	if len(segment) < KeyLength {
		return false
	}
	upper, lower, digit, joined := kinds(segment)
	return digit && (upper && lower || !joined && (upper || lower))
}

// mixed answers whether text is a key by the letters it mixes: long, with an
// upper-case letter, a lower-case one and a digit, and between them -, _ and :
// at the most, as the token of a chat's webhook and a bot's bot<id>:<token>
// are. A slug, a date, a UUID and a hash are written in one case.
func mixed(text string) bool {
	upper, lower, digit, _ := kinds(text)
	return len(text) >= KeyLength && upper && lower && digit
}

// kinds answers whether text holds an upper-case ASCII letter, a lower-case
// one, a digit, and one of -, _ and :, and none of them where it holds any
// other byte.
func kinds(text string) (upper, lower, digit, joined bool) {
	for at := range len(text) {
		switch b := text[at]; {
		case 'A' <= b && b <= 'Z':
			upper = true
		case 'a' <= b && b <= 'z':
			lower = true
		case '0' <= b && b <= '9':
			digit = true
		case b == '-' || b == '_' || b == ':':
			joined = true
		default:
			return false, false, false, false
		}
	}
	return upper, lower, digit, joined
}

// lines is the lines of text as Rust reads them: cut at each line feed,
// without a carriage return before it, and with no line after a last line
// feed. A carriage return that ends the text is kept.
func lines(text string) []string {
	every := strings.Split(text, "\n")
	last := every[len(every)-1]
	ended := every[:len(every)-1]
	for at := range ended {
		ended[at] = strings.TrimSuffix(ended[at], "\r")
	}
	if last == "" {
		return ended
	}
	return append(ended, last)
}

// prefix is the first most characters of text.
func prefix(text string, most uint) string {
	var count uint
	for at := range text {
		if count == most {
			return text[:at]
		}
		count++
	}
	return text
}

// Withholder is the rules, showing a marker in place of a value.
//
// What a caller chooses is the marker, never the splitting: one line
// cannot be read as a setting in one place and as a sentence in another.
// The zero Withholder, and a nil one, show [Redacted], as the rules
// [Withheld] reads do.
type Withholder struct {
	marker string
}

// NewWithholder is the rules, showing marker in place of a value, or
// nothing where the marker is blank: a value replaced by nothing reads as a
// value that was never there.
func NewWithholder(marker string) (*Withholder, bool) {
	if trimmed(marker) == "" {
		return nil, false
	}
	return &Withholder{marker: marker}, true
}

// standard is the rules, showing [Redacted].
var standard = &Withholder{marker: Redacted}

// Marker is what is shown in place of a value.
func (w *Withholder) Marker() string {
	return w.mark()
}

// mark is what is shown in place of a value: the marker the withholder was
// made with, or [Redacted] where it was made with none. A blank marker
// would match every value as one withheld before.
func (w *Withholder) mark() string {
	if w == nil || w.marker == "" {
		return Redacted
	}
	return w.marker
}

// Withheld is one line of prose as it is safe to show, with the marker
// words answering about names.
func (w *Withholder) Withheld(line string) string {
	return w.WithheldBy(line, func(name string) bool { return !IsSecret(name) })
}

// WithheldText is every line of text, each withheld where it carries a
// credential.
func (w *Withholder) WithheldText(text string) string {
	shown := lines(text)
	for at, line := range shown {
		shown[at] = w.Withheld(line)
	}
	return strings.Join(shown, "\n")
}

// Excerpt is at most most characters of said, withheld before it is cut,
// so that a credential the cut goes through is withheld whole: a URL's
// password is known by the `@` after it, which a cut before it takes away.
//
// Four times as many characters, and 1024 at the least, are withheld
// before the cut, and the cut is withheld again, which may make the excerpt
// longer.
func (w *Withholder) Excerpt(said string, most uint) string {
	read := said
	if most <= math.MaxUint/4 {
		read = prefix(said, max(4*most, 1024))
	}
	return w.WithheldText(prefix(w.WithheldText(read), most))
}

// WithheldBy is one line as it is safe to show: a setting whose name
// vouchedFor does not take keeps its name and loses its value.
//
// The separator is whichever of `:` and `=` comes first, because either can
// appear inside the other's value. What stands before it is a name only
// where it is one and what follows is a value rather than a clause; a
// sentence is read for the credentials inside it instead.
func (w *Withholder) WithheldBy(given string, vouchedFor func(name string) bool) string {
	// A JWT is known by its shape wherever it stands, before the line is
	// read for a name: no list vouches for one.
	line := w.withoutTokens(given)
	at := strings.IndexAny(line, ":=")
	if at < 0 {
		return line
	}
	name, separator, value := line[:at], line[at:at+1], line[at+1:]
	// A name with nothing after it opens a block, and a value an earlier
	// pass withheld has nothing left to take.
	if trimmed(value) == "" || w.alreadyWithheld(value) {
		return line
	}
	named := trimmed(name)
	if hidesTheLine(named) {
		return name + separator + " " + w.mark()
	}
	if !readsAsName(named) || !readsAsSetting(named, value) || vouchedFor(named) {
		return w.withheldWithin(line)
	}
	return name + separator + " " + w.mark()
}

// WithoutQuery is a value with anything after its question mark withheld:
// an address is worth showing and the key riding in its query string is
// not, and which parameter holds it cannot be told.
func (w *Withholder) WithoutQuery(value string) string {
	address, _, found := strings.Cut(value, "?")
	if found {
		return address + "?" + w.mark()
	}
	return value
}

// WithoutCredentials is a value with every place a URL can carry a
// credential in withheld: the query, a fragment of parameters, the login in
// front of each host, and a path segment that is a key.
func (w *Withholder) WithoutCredentials(value string) string {
	shown := withinPath(w.addressed(value), w.withoutGiven)
	return w.withoutFragment(w.WithoutQuery(shown))
}

// urlWithoutCredentials is the text of a URL, whole or not, with every place
// it can carry a credential in withheld: [Withholder.WithoutCredentials]
// finds an address by its ://, and what a caller holds as a URL is one
// without it too.
func (w *Withholder) urlWithoutCredentials(url string) string {
	if hasScheme(url) {
		return w.WithoutCredentials(url)
	}
	if strings.HasPrefix(url, "//") {
		return strings.TrimPrefix(w.WithoutCredentials("https:"+url), "https:")
	}
	return w.PathWithoutCredentials(url)
}

// PathWithoutCredentials is a path held without the address it is of, such
// as a request's target, with every place it can carry a credential in
// withheld, as [Withholder.WithoutCredentials] withholds them in the whole
// address. A text that opens with no / may be an address written without its
// scheme, so what stands before an @ in it goes as a login does.
func (w *Withholder) PathWithoutCredentials(path string) string {
	login := ""
	if rest, found := loginWithoutScheme(path); found {
		login, path = w.mark(), rest
	}
	shown := w.withoutGiven(w.withoutKeys(w.withoutLogins(path)))
	return login + w.withoutParameters(w.WithoutQuery(shown))
}

// withoutFragment is a value with a fragment of parameters withheld
// wholesale, as a query is: only in an address, and only where the
// fragment holds a parameter, since `#top` is a place on a page.
func (w *Withholder) withoutFragment(value string) string {
	address, _, _ := strings.Cut(value, "#")
	if strings.Contains(address, "://") {
		return w.withoutParameters(value)
	}
	return value
}

// withoutParameters is the value with what follows its # withheld where it
// holds a parameter or a key.
func (w *Withholder) withoutParameters(value string) string {
	address, fragment, _ := strings.Cut(value, "#")
	if strings.Contains(fragment, "=") || mixed(fragment) {
		return address + "#" + w.mark()
	}
	return value
}

// addressed is a value with its logins and the keys of its paths withheld.
func (w *Withholder) addressed(value string) string {
	return withinPath(w.withoutLogins(value), w.withoutKeys)
}

// withoutLogins is the value with the login in front of every host in it
// withheld, whole: a token can be the name.
func (w *Withholder) withoutLogins(value string) string {
	var shown strings.Builder
	rest := value
	for {
		before, after, found := strings.Cut(rest, "://")
		if !found {
			break
		}
		shown.WriteString(before)
		shown.WriteString("://")
		if at, ok := loginEnds(after); ok {
			shown.WriteString(w.mark())
			rest = after[at:]
		} else {
			rest = after
		}
	}
	shown.WriteString(rest)
	return shown.String()
}

// withinPath is value with its path as shown answers it, where it is an
// address with a path.
func withinPath(value string, shown func(string) string) string {
	scheme, rest, found := strings.Cut(value, "://")
	if !found {
		return value
	}
	authority, path, slash := strings.Cut(rest, "/")
	// A / in a query or a fragment opens no path.
	if !slash || strings.ContainsAny(authority, "?#") {
		return value
	}
	return scheme + "://" + authority + "/" + shown(path)
}

// withoutGiven is path, with its query and its fragment, with the parameters
// of each of its segments withheld. It is for a value that is a URL, and no
// part of [Withholder.Withheld]: in prose, what follows a ; is as often the
// next pair of a connection string, which is read by its name.
func (w *Withholder) withoutGiven(path string) string {
	ends := indexOr(path, func(r rune) bool { return r == '?' || r == '#' })
	segments := strings.Split(path[:ends], "/")
	for at, segment := range segments {
		if name, opener, _ := nameAndGiven(segment); opener != "" {
			segments[at] = name + opener + w.mark()
		}
	}
	return strings.Join(segments, "/") + path[ends:]
}

// withoutKeys is path, with its query and its fragment, with every segment
// that is a key withheld: one after a segment that names a credential, and
// one that is long and dense enough to read as a key on its own.
func (w *Withholder) withoutKeys(path string) string {
	ends := indexOr(path, func(r rune) bool { return r == '?' || r == '#' })
	afterAName := false
	segments := strings.Split(w.withoutTokens(path[:ends]), "/")
	for at, segment := range segments {
		name, opener, given := nameAndGiven(segment)
		named := namesAKey(name)
		keyed := afterAName && !named || readsAsKey(name)
		afterAName = named
		if keyed && name != "" && !w.alreadyWithheld(name) {
			segments[at] = w.mark() + opener + given
		}
	}
	return strings.Join(segments, "/") + path[ends:]
}

// alreadyWithheld answers whether what stands after a separator is the
// front of the marker, left by an earlier pass.
func (w *Withholder) alreadyWithheld(value string) bool {
	return strings.HasPrefix(w.mark(), trimmed(value))
}

// withheldWithin is a line of prose, with any credential in it withheld. A
// line that needed nothing is answered as it came, and one that did is
// rebuilt from its words.
//
// The rules for one word are applied in turn, each to what the one before
// it left: the address rules first, the setting rule next, then each pair
// of the word, and the query and fragment rules last.
func (w *Withholder) withheldWithin(line string) string {
	var safe []string
	redactNext := false
	for _, word := range words(line) {
		if redactNext {
			redactNext = false
			if w.alreadyWithheld(word) {
				safe = append(safe, word)
			} else {
				safe = append(safe, w.mark())
			}
			continue
		}
		header, isHeader := strings.CutSuffix(word, ":")
		if isHeader && hidesTheLine(header) {
			safe = append(safe, word, w.mark())
			break
		}
		shown := w.withheldWord(word)
		safe = append(safe, shown)
		// `api_key: abc123`, where what stands in front of the colon is a
		// field's name and not a sentence's word.
		redactNext = shown == word && isHeader && IsSecret(header) && namesAField(header)
	}
	rebuilt := strings.Join(safe, " ")
	if strings.Contains(rebuilt, w.mark()) {
		return rebuilt
	}
	return line
}

// withheldWord is one word of prose with the rules for one word applied in
// turn, each to what the one before it left.
func (w *Withholder) withheldWord(word string) string {
	addressed := w.addressed(word)
	set, joined := w.joined(addressed)
	if !joined {
		set = addressed
	}
	paired := w.paired(set)
	queried, isQueried := w.queried(paired)
	if !isQueried {
		queried = paired
	}
	return w.withoutFragment(queried)
}

// joined is one word that is a whole setting, `api_key=abc123` or
// `api_key:abc123`, withheld, from the first `:` or `=` whose name is
// secret.
func (w *Withholder) joined(word string) (string, bool) {
	var found []int
	for _, separator := range []byte{':', '='} {
		if at := strings.IndexByte(word, separator); at >= 0 {
			found = append(found, at)
		}
	}
	slices.Sort(found)
	for _, at := range found {
		if IsSecret(word[:at]) {
			value := word[at+1:]
			if value != "" && !w.alreadyWithheld(value) {
				return word[:at+1] + w.mark(), true
			}
			return "", false
		}
	}
	return "", false
}

// paired is a word of pairs, `a=1&token=<token>`, with the value of every
// pair whose name is secret withheld.
func (w *Withholder) paired(word string) string {
	var shown strings.Builder
	start := 0
	for at := 0; at <= len(word); at++ {
		if at < len(word) && word[at] != '&' && word[at] != ';' {
			continue
		}
		if pair := word[start:at]; pair != "" {
			if set, ok := w.joined(pair); ok {
				shown.WriteString(set)
			} else {
				shown.WriteString(pair)
			}
		}
		if at < len(word) {
			shown.WriteByte(word[at])
		}
		start = at + 1
	}
	return shown.String()
}

// queried is one word carrying a query of parameters, with the query
// withheld wholesale.
func (w *Withholder) queried(word string) (string, bool) {
	_, query, found := strings.Cut(word, "?")
	if found && strings.Contains(query, "=") {
		return w.WithoutQuery(word), true
	}
	return "", false
}

// withoutTokens is text with each JWT in it as the marker.
func (w *Withholder) withoutTokens(text string) string {
	var shown strings.Builder
	at := 0
	for {
		start, end, found := jwtIn(text, at)
		if !found {
			break
		}
		shown.WriteString(text[at:start])
		shown.WriteString(w.mark())
		at = end
	}
	shown.WriteString(text[at:])
	return shown.String()
}

// Withheld is one line of prose as it is safe to show, with [Redacted] in
// place of what is withheld. See [Withholder.Withheld].
func Withheld(line string) string { return standard.Withheld(line) }

// WithheldBy is one line, where vouchedFor says which names keep their
// values. See [Withholder.WithheldBy].
func WithheldBy(line string, vouchedFor func(name string) bool) string {
	return standard.WithheldBy(line, vouchedFor)
}

// WithheldText is every line of text, each withheld where it carries a
// credential.
func WithheldText(text string) string { return standard.WithheldText(text) }

// Excerpt is at most most characters of said, withheld before it is cut.
// See [Withholder.Excerpt].
func Excerpt(said string, most uint) string { return standard.Excerpt(said, most) }

// WithoutQuery is a value with anything after its question mark withheld.
func WithoutQuery(value string) string { return standard.WithoutQuery(value) }

// WithoutCredentials is a value with every place a URL can carry a
// credential in withheld.
func WithoutCredentials(value string) string { return standard.WithoutCredentials(value) }

// PathWithoutCredentials is a path held without the address it is of, with
// every place it can carry a credential in withheld.
func PathWithoutCredentials(path string) string { return standard.PathWithoutCredentials(path) }
