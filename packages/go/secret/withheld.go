package secret

import (
	"encoding/json"
	"fmt"
	"log/slog"
	"math"
	"slices"
	"strings"
	"unicode/utf8"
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

// LoginIn is where a URL carries a login in front of its host: what stands
// before `://`, the login, and the rest from its `@` on. It is read out of
// the authority alone, so an `@` in a path or a query is not mistaken for
// one, and at the last `@` in it, which is the one every client splits on.
func LoginIn(value string) (Login, bool) {
	scheme, rest, found := strings.Cut(value, "://")
	if !found {
		return Login{}, false
	}
	at, ok := loginsOf(rest).ends(0)
	if !ok {
		return Login{}, false
	}
	return Login{scheme: scheme, login: New(rest[:at]), rest: rest[at:]}, true
}

// hasScheme answers whether url opens with a scheme and its ://, as a whole
// URL does.
func hasScheme(url string) bool {
	scheme, _, found := strings.Cut(url, "://")
	return found && isScheme(scheme)
}

// isScheme answers whether text is written as a scheme is.
func isScheme(text string) bool {
	if text == "" || !asciiAlphanumeric(text[0]) || isDigit(text[0]) {
		return false
	}
	return holdsOnly(text, func(b byte) bool { return asciiAlphanumeric(b) || b == '+' || b == '-' || b == '.' })
}

// loginWritten is where the login ends in rest, what follows an address's
// `://`: as it is written first, since a `/` that is percent-encoded is a part
// of a login, and then as it is read, where its `@` is percent-encoded.
func loginWritten(rest string) (int, bool) {
	written := loginsOf(rest)
	if at, ok := written.ends(0); ok {
		return at, true
	}
	read, ok := loginsOf(standsFor(rest)).ends(0)
	if !ok {
		return 0, false
	}
	at := writtenAt(rest, read, 0)
	return at, !inGiven(rest[:written.paths.first(at)], at)
}

// inGiven answers whether at is within the parameters of the last segment of
// address, which are withheld as such: a percent-encoded `@` there closes no
// login.
func inGiven(address string, at int) bool {
	starts := strings.LastIndexByte(address[:at], '/') + 1
	name, _, _ := nameAndGiven(address[starts:])
	return at >= starts+len(name)
}

// loginWithoutScheme is what follows the login of a URL written without its
// scheme, from its `@` on, and whether it has one. A text that opens with a
// `/` is a path, whose `@` is its own, and so is an `@` past the first `/`,
// as in `packages/@scope/name`. A version after it makes a package of what
// stands in front, `name@1.2.3`, unless that holds a `:`.
func loginWithoutScheme(url string) (string, bool) {
	at, found := loginWritten(url)
	if !found {
		// A scheme with a slash too few, `https:/<login>@host`.
		cut := schemeCut(url)
		if at, found = loginWritten(url[cut:]); !found || cut == 0 {
			return "", false
		}
		at += cut
	}
	login := standsFor(url[:at])
	if login == "" || strings.HasPrefix(login, "/") {
		return "", false
	}
	host := standsFor(url[at:])[1:]
	if isVersion(host[:indexOr(host, endsAuthority)]) && !strings.Contains(login, ":") {
		return "", false
	}
	return url[at:], true
}

// schemeCut is where the scheme url opens with ends, with the slashes after
// its `:`, or 0 where it opens with none.
func schemeCut(url string) int {
	scheme, rest, found := strings.Cut(url, ":")
	after := strings.TrimLeft(rest, `/\`)
	if !found || !isScheme(scheme) || len(after) == len(rest) {
		return 0
	}
	return len(url) - len(after)
}

// isVersion answers whether host is a version, `1.2.3-rc.1` or `v2`, and no
// address of a machine.
func isVersion(host string) bool {
	number, prefixed := strings.CutPrefix(host, "v")
	labels := strings.Split(number, ".")
	numbers := 0
	for at, label := range labels {
		digits := label != "" && allDigits(label)
		if digits {
			numbers++
		}
		written := holdsOnly(label, func(b byte) bool { return asciiAlphanumeric(b) || b == '+' || b == '-' })
		if at == 0 && !digits || label == "" || !written {
			return false
		}
	}
	return prefixed || len(labels) != 4 || numbers != 4
}

// openerAt is what opens the parameters text starts with, or nothing where
// it starts with none: a `;`, or a `;`, a `?` or a `#` that is
// percent-encoded, so that what follows stands in the path.
func openerAt(text string) string {
	if strings.HasPrefix(text, ";") {
		return ";"
	}
	if len(text) >= escapeLength {
		switch opens := text[:escapeLength]; upper(opens) {
		case "%3B", "%3F", encodedFragment:
			return opens
		default:
		}
	}
	return ""
}

// encodedFragment is a `#` that is percent-encoded.
const encodedFragment = "%23"

// nameAndGiven is a path segment's name, what opens the parameters it is
// given, and those: from the first opener, where a `=` stands somewhere
// after it, or where a key stands after a percent-encoded `#`. Without them
// the name is the whole segment and the rest is empty.
func nameAndGiven(segment string) (string, string, string) {
	for at := range len(segment) {
		opens := openerAt(segment[at:])
		if opens == "" {
			continue
		}
		given := segment[at+len(opens):]
		if strings.Contains(given, "=") || strings.Contains(given, "%3D") || strings.Contains(given, "%3d") ||
			opens == encodedFragment && readsAsKey(standsFor(given), false) {
			return segment[:at], opens, given
		}
		break
	}
	return segment, "", ""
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
	strict bool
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

// Strict is the same rules, withholding what only may be a credential as
// well, for a surface where one shown costs more than a name lost:
//
//   - a path segment that holds a credential's word anywhere names the next
//     one: /rsskey/<key>, and so /keyboard/layout too;
//   - every run of 20 ASCII letters and digits or more that holds both is
//     withheld wherever it stands, in a path with its whole segment.
//
// Whatever the rules withhold without this, they withhold with it.
func (w *Withholder) Strict() *Withholder {
	return &Withholder{marker: w.mark(), strict: true}
}

// IsStrict answers whether what only may be a credential is withheld too, as
// [Withholder.Strict] says.
func (w *Withholder) IsStrict() bool { return w != nil && w.strict }

// shortestRun is how many letters and digits a strict reading takes for a key.
const shortestRun = 20

// withoutRunsIn is text with each run of letters and digits that only may be a
// key as marker.
func withoutRunsIn(text, marker string) string {
	var shown strings.Builder
	start := 0
	for at := 0; at <= len(text); at++ {
		if at < len(text) && asciiAlphanumeric(text[at]) {
			continue
		}
		run := text[start:at]
		if len(run) >= shortestRun && strings.ContainsAny(run, asciiDigits) && strings.Trim(run, asciiDigits) != "" {
			run = marker
		}
		shown.WriteString(run)
		// What ends the run stays, and no more of it than there is.
		ends := text[at:]
		shown.WriteString(ends[:min(len(ends), 1)])
		start = at + 1
	}
	return shown.String()
}

// withoutRuns is shown, what the rules left of a text, without the runs that
// only may be a key, where the reading is strict.
func (w *Withholder) withoutRuns(shown string) string {
	if !w.IsStrict() {
		return shown
	}
	parts := strings.Split(shown, w.mark())
	for at, part := range parts {
		parts[at] = withoutRunsIn(part, w.mark())
	}
	return strings.Join(parts, w.mark())
}

// holdsARun answers whether standing holds a run that a strict reading takes
// for a key.
func (w *Withholder) holdsARun(standing string) bool {
	return w.IsStrict() && withoutRunsIn(standing, "") != standing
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
// longer: what reads as a sentence whole, such as `Session: a b`, can read
// as a credential cut short.
//
// A credential can still run past what is read: a JWT of a few kilobytes is
// known by the `.` after its claims, which is not read. So where said goes
// on past what is read, its last word, which that end cuts, is withheld
// whole wherever the excerpt reaches into it.
func (w *Withholder) Excerpt(said string, most uint) string {
	read := said
	if most <= math.MaxUint/4 {
		read = prefix(said, max(4*most, 1024))
	}
	if len(read) < len(said) {
		read = w.withoutLastWord(read)
	}
	return w.WithheldText(prefix(w.WithheldText(read), most))
}

// withoutLastWord is read with its last word, what follows its last white
// space, as the marker: a word cut short is read as nothing else could be.
func (w *Withholder) withoutLastWord(read string) string {
	front := strings.TrimRightFunc(read, func(r rune) bool { return !isWhite(r) })
	if front == read {
		return read
	}
	return front + w.mark()
}

// WithheldBy is one line as it is safe to show: a setting whose name
// vouchedFor does not take keeps its name and loses its value.
//
// The separator is whichever of `:` and `=` comes first, because either can
// appear inside the other's value. What stands before it is a name only
// where it is one and what follows is a value rather than a clause; a
// sentence is read for the credentials inside it instead.
func (w *Withholder) WithheldBy(given string, vouchedFor func(name string) bool) string {
	return w.withoutRuns(w.withheldLine(given, vouchedFor))
}

// withheldLine is [Withholder.WithheldBy], but for the runs a strict reading
// withholds.
func (w *Withholder) withheldLine(given string, vouchedFor func(name string) bool) string {
	// A JWT is known by its shape wherever it stands, before the line is
	// read for a name: no list vouches for one.
	line := w.withoutTokens(given)
	at := strings.IndexAny(line, ":=")
	if at < 0 {
		// Only a path's query can hold a key here, and a line that loses
		// none is kept with its white space.
		if slices.ContainsFunc(w.words(line), func(word string) bool { return w.withoutAsked(word) != word }) {
			return w.withheldWithin(line)
		}
		return line
	}
	name, separator, value := line[:at], line[at:at+1], line[at+1:]
	// A name with nothing after it opens a block, and a value an earlier
	// pass withheld has nothing left to take.
	if w.alreadyWithheld(value) {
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
	return w.withoutRuns(w.withoutFragment(w.WithoutQuery(shown)))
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
	return w.withoutRuns(login + w.withoutParameters(w.WithoutQuery(shown)))
}

// withoutFragment is a value with a fragment of parameters withheld
// wholesale, as a query is: only in an address, and whole only where the
// fragment holds a parameter, since `#top` is a place on a page.
func (w *Withholder) withoutFragment(value string) string {
	address, _, _ := strings.Cut(value, "#")
	if strings.Contains(address, "://") {
		return w.withoutParameters(value)
	}
	return value
}

// withoutParameters is the value with what follows its # as shownBehind
// shows it.
func (w *Withholder) withoutParameters(value string) string {
	address, fragment, found := strings.Cut(value, "#")
	if !found {
		return value
	}
	return address + "#" + w.shownBehind(fragment)
}

// shownBehind is what is shown of what follows the ? or the # of an address:
// nothing of it where it holds a parameter or a key, and the rest of a path
// where it opens as one. A page that is a whole application writes its routes
// there, as `#/reset-token/<token>` or `#!/reset-token/<token>`.
func (w *Withholder) shownBehind(behind string) string {
	standing := standsFor(behind)
	if strings.Contains(standing, "=") || readsAsKey(standing, false) || w.holdsARun(standing) {
		return w.mark()
	}
	if !strings.HasPrefix(strings.TrimPrefix(standing, "!"), "/") {
		return behind
	}
	// The ! is no segment of the path.
	if path, found := strings.CutPrefix(behind, "!"); found {
		return "!" + w.withoutKeys(path)
	}
	return w.withoutKeys(behind)
}

// addressed is a value with its logins and the keys of its paths withheld.
func (w *Withholder) addressed(value string) string {
	return withinPath(w.withoutLogins(value), w.withoutKeys)
}

// withoutLogins is the value with the login in front of every host in it
// withheld, whole: a token can be the name. An address inside another's path
// may be percent-encoded, and so may the `@` that closes a login, so each is
// found in what the value stands for, and what is not withheld is kept as it
// is written.
func (w *Withholder) withoutLogins(value string) string {
	var shown strings.Builder
	read := standsFor(value)
	written, standing := loginsOf(value), loginsOf(read)
	kept, raw, stood := 0, 0, 0
	for {
		found := strings.Index(read[stood:], "://")
		if found < 0 {
			break
		}
		opens := found + len("://")
		raw, stood = writtenAt(value, opens, raw), stood+opens
		at, ok := written.ends(raw)
		if !ok {
			var ends int
			if ends, ok = standing.ends(stood); ok {
				at = writtenAt(value, ends-stood, raw)
				// Its segment is read up to the next address, whose own it
				// is not.
				stops := len(value)
				if following := strings.Index(read[ends:], "://"); following >= 0 {
					stops = writtenAt(value, following, at)
				}
				ok = !inGiven(value[raw:min(stops, written.paths.first(at))], at-raw)
			}
		}
		if ok {
			shown.WriteString(value[kept:raw])
			shown.WriteString(w.mark())
			stood += len(standsFor(value[raw:at]))
			kept, raw = at, at
		}
	}
	shown.WriteString(value[kept:])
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
// one that is long and dense enough to read as a key on its own. A segment is
// read by what it stands for, so `bot<id>%3A<token>` is the key that
// `bot<id>:<token>` is, and is withheld as it is written.
func (w *Withholder) withoutKeys(path string) string {
	ends := indexOr(path, func(r rune) bool { return r == '?' || r == '#' })
	var said announced
	segments := strings.Split(w.withoutTokens(path[:ends]), "/")
	for at, segment := range segments {
		name, opener, given := nameAndGiven(segment)
		if isPassedOver(standsFor(name)) {
			// An empty segment is none, nor is one a client takes out, and
			// stands between a name and its credential.
			continue
		}
		if said.credential && !isAKeyName(name) {
			// What follows a credential's name is the credential, whole,
			// whatever it says, but for another name.
			said = announced{}
			segments[at] = w.withheldPiece(name) + opener + given
			continue
		}
		if said.suspect && !isAKeyName(name) {
			// It goes whole, and what it says of the next is what it says to
			// every reading.
			w.withoutPieces(name, &said)
			said.suspect = false
			segments[at] = w.withheldPiece(name) + opener + given
			continue
		}
		segments[at] = w.withoutPieces(name, &said) + opener + given
	}
	return strings.Join(segments, "/") + path[ends:]
}

// announced is what a segment of a path says of the next one: that it is a
// credential, that forty hexadecimal digits in it are a commit's hash, or that
// it stands behind another that is shown, as a name behind its owner's does.
// What a strict reading alone takes for one is suspect, and kept apart: what
// the rules withhold without that reading, they withhold with it.
type announced struct {
	credential, suspect, commit, owned bool
}

// isPassedOver answers whether segment is none: an empty one, or one that a
// client takes out of a path.
func isPassedOver(segment string) bool {
	return segment == "" || segment == "." || segment == ".."
}

// withoutPieces is name, a segment's, with every part of it that is a key
// withheld. A `/` that is percent-encoded parts it as one does a path, and
// said is what the part in front says of the next.
func (w *Withholder) withoutPieces(name string, said *announced) string {
	var shown strings.Builder
	for rest := name; ; {
		slash := escapedSlash(rest)
		piece := rest
		if slash >= 0 {
			piece = rest[:slash]
		}
		if standing := standsFor(piece); !isPassedOver(standing) && w.isKeyed(standing, said) {
			piece = w.withheldPiece(piece)
		}
		shown.WriteString(piece)
		if slash < 0 {
			return shown.String()
		}
		after := slash + escapeLength
		shown.WriteString(rest[slash:after])
		rest = rest[after:]
	}
}

// isKeyed answers whether standing, a part of a path, is a credential, by
// itself or by what is said in front of it, which is then what it says of the
// next.
func (w *Withholder) isKeyed(standing string, said *announced) bool {
	named := !isAKeyName(standing)
	sure := said.credential && named ||
		readsAsKey(beforeACommit(standing, said.owned), said.commit) || w.withoutTokens(standing) != standing
	keyed := sure || said.suspect && named || w.holdsARun(standing)
	*said = announced{
		credential: !sure && namesAKey(standing),
		suspect:    w.IsStrict() && !keyed && holdsACredentialWord(standing),
		commit:     !sure && namesACommit(standing),
		owned:      !sure,
	}
	return keyed
}

// beforeACommit is what stands in front of the `@` in standing where a commit's
// hash follows it, as in `/actions/checkout@<hash>`, and otherwise all of it.
// What no other segment is in front of, and is not owned, is a login as likely,
// and after the name of a credential, forty hexadecimal digits are that
// credential. What is in front of the `@` may be one itself.
func beforeACommit(standing string, owned bool) string {
	at := strings.LastIndexByte(standing, '@')
	if !owned || at < 1 || !isACommit(standing[at+1:]) || namesAKey(standing[:at]) {
		return standing
	}
	return standing[:at]
}

// escapedSlash is where in text the first `/` that is percent-encoded is, or
// -1 where there is none.
func escapedSlash(text string) int {
	for at := range len(text) {
		if written := text[at:]; strings.HasPrefix(written, "%2F") || strings.HasPrefix(written, "%2f") {
			return at
		}
	}
	return -1
}

// withheldPiece is a piece of a path, a credential, withheld, or as it is
// where it is empty or an earlier pass withheld it.
func (w *Withholder) withheldPiece(piece string) string {
	if w.alreadyWithheld(standsFor(piece)) {
		return piece
	}
	return w.mark()
}

// alreadyWithheld answers whether value holds nothing left to withhold: it
// is the marker, left by an earlier pass, or nothing at all.
//
// It is the whole marker and never a front of it: a project words its own,
// and under a marker of `hidden`, `password: hid` holds a password. A marker
// an excerpt cut short is written whole again.
func (w *Withholder) alreadyWithheld(value string) bool {
	value = trimmed(value)
	return value == "" || value == trimmed(w.mark())
}

// words are the words of line, where the marker is part of one word, white
// space and all: read word by word, a marker of several words is withheld
// in half, and grows on every pass.
func (w *Withholder) words(line string) []string {
	marker := trimmed(w.mark())
	var found []string
	// Where the word being read starts, and where the last marker ends.
	start, past := 0, 0
	for at, character := range line {
		switch {
		case at < past:
		case strings.HasPrefix(line[at:], marker):
			past = at + len(marker)
		case isWhite(character):
			found = append(found, line[start:at])
			start = at + utf8.RuneLen(character)
		}
	}
	found = append(found, line[start:])
	return slices.DeleteFunc(found, func(word string) bool { return word == "" })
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
	for _, word := range w.words(line) {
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
	return w.withoutAsked(w.withoutFragment(queried))
}

// withoutAsked is one word with its query shown as far as no parameter says
// that it is one: of an address as a fragment of it is, and of a path, as a
// log writes a request, whole but for a key.
func (w *Withholder) withoutAsked(word string) string {
	front, rest, _ := strings.Cut(word, "?")
	if strings.Contains(front, "://") {
		query, _, _ := strings.Cut(rest, "#")
		return word[:len(word)-len(rest)] + w.shownBehind(query) + rest[len(query):]
	}
	// A quote around a path ends its query, and a \ past its last / makes
	// source of it, and no path.
	ends := indexOr(rest, func(r rune) bool { return r == '#' || r == '"' || r == '\\' })
	if strings.LastIndexByte(front, '/') <= strings.LastIndexByte(front, '\\') || !w.asksAKey(standsFor(rest[:ends])) {
		return word
	}
	return front + "?" + w.mark() + rest[ends:]
}

// asksAKey answers whether query, of a path in prose and read by what it
// stands for, holds a parameter whose name is secret, or is a key. A route in
// it is none, as prose keeps a path.
func (w *Withholder) asksAKey(query string) bool {
	for _, pair := range strings.FieldsFunc(query, func(r rune) bool { return r == '&' || r == ';' }) {
		if _, found := w.joined(pair); found {
			return true
		}
	}
	isRoute := strings.HasPrefix(strings.TrimPrefix(query, "!"), "/")
	return !isRoute && readsAsKey(query, false)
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
			if !w.alreadyWithheld(value) {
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
		before, after, found := jwtIn(text, at)
		if !found {
			break
		}
		shown.WriteString(before)
		shown.WriteString(w.mark())
		at = len(text) - len(after)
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
