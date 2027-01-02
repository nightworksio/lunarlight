package secret

import (
	"crypto/sha256"
	"crypto/subtle"
	"encoding/json"
	"errors"
	"fmt"
	"log/slog"
	"slices"
	"strings"
	"time"
)

// Redacted is what is shown in place of a secret's value, in every
// language.
const Redacted = "[REDACTED]"

// RedactedPrefix is what every redaction opens with, named or not: what a
// scan for a place a value was taken out looks for, and what a text
// already redacted is told by.
const RedactedPrefix = "[REDACTED"

// Named is what a named secret is shown opening with, before its name and a
// `]`: [RedactedPrefix] and a `:`.
const Named = RedactedPrefix + ":"

// StandIn is the value a stand-in holds ([NewStandIn]): plain enough for
// every rule a credential is held to (printable ASCII, no white space, a
// token of RFC 6750's Bearer and a field-value of RFC 9110), and plainly no
// credential, so a request written with it is written as a real one is
// and could reach nothing.
const StandIn = "stand-in"

// Redaction is how a secret named name is shown: `[REDACTED:NAME]`, with
// the name as it is. A secret with no name is shown as [Redacted]. It is
// what [Secret.Redacted] answers, for a caller that writes a redaction by a
// name it holds no secret of.
func Redaction(name string) string {
	return Named + name + "]"
}

// errEncoded is what every binary encoder is answered: a secret is not
// written out to be read back.
var errEncoded = errors.New("secret: a secret is not encoded: encode what its Expose answers, where it must be")

// shown writes redaction as fmt is asked to write a value: with its width,
// its flags and its precision, as a text whatever the verb, so that no
// verb, %x and %q among them, shows anything else.
func shown(state fmt.State, redaction string) {
	_, _ = fmt.Fprintf(state, fmt.FormatString(state, 's'), redaction)
}

// Secret is a secret's value, with the name its configuration gives it
// where it has one, when it stops being good where it is issued for a
// time, and the hosts it may be sent to where it is bound to any
// ([Secret.OnlyTo]). The zero Secret holds the empty value, no name and no
// expiry, and is bound to no hosts.
//
// The value is held in a function's closure rather than in a field, so a
// printer that walks a struct's fields, or follows its pointers, finds no
// text of it. It leaves through [Secret.Expose] and nothing else.
type Secret struct {
	name    string
	named   bool
	expires time.Time
	timed   bool
	bound   *Bound
	value   func() string
}

// held is value, kept in a closure.
func held(value string) func() string {
	return func() string { return value }
}

// New is the secret whose value is value, with no name.
func New(value string) Secret {
	return Secret{value: held(value)}
}

// NewNamed is the secret name, whose value is value. The name is shown
// wherever the value would be, so it is never a part of the secret itself.
func NewNamed(name, value string) Secret {
	return Secret{name: name, named: true, value: held(value)}
}

// NewStandIn is a stand-in for the secret name, for what writes a request
// it never sends, such as a dry run or a preview: its value is [StandIn],
// so a header written from it is written as one from the real secret
// would be, where an empty value would leave a header that cannot be
// written (`Bearer ` and nothing). It is shown by its name, as the real
// secret is.
func NewStandIn(name string) Secret {
	return NewNamed(name, StandIn)
}

// Name is what the configuration calls the secret, and whether it has a
// name.
func (s Secret) Name() (string, bool) {
	return s.name, s.named
}

// WithExpires is the same secret, good until at and not from then on: a
// credential issued for a time, such as a token minted for an hour. The
// instant is no secret, and [Secret.Expires] answers it, but the secret is
// shown by its name alone, as every secret is. A caller that sends the
// value asks [Secret.ExpiredAt] whether to renew it first, at the instant
// its clock tells. Values that are learned hold it to the end of the
// millisecond it expires in.
func (s Secret) WithExpires(at time.Time) Secret {
	s.expires, s.timed = at, true
	return s
}

// Expires is when the secret stops being good, and whether it was issued
// for a time.
func (s Secret) Expires() (time.Time, bool) {
	return s.expires, s.timed
}

// ExpiredAt answers whether the secret is no longer good at now: from the
// instant it expires on, that instant included, as a token valid until a
// time is refused at it. A secret issued for no time never expires.
func (s Secret) ExpiredAt(now time.Time) bool {
	return s.timed && !now.Before(s.expires)
}

// Expose is the value, for the code that sends it and nothing else:
// whatever is done with what it answers, writing it to a log included, is
// done by a caller that wrote Expose.
func (s Secret) Expose() string {
	if s.value == nil {
		return ""
	}
	return s.value()
}

// Redacted is how the secret is shown wherever its value would be:
// `[REDACTED:NAME]`, or `[REDACTED]` where it has no name.
func (s Secret) Redacted() string {
	if s.named {
		return Redaction(s.name)
	}
	return Redacted
}

// SameAs answers whether other has the same name, the same expiry, the
// same hosts it is bound to and the same value. Every byte of the values
// is compared whatever the first difference, so the time taken says
// nothing of where they differ.
func (s Secret) SameAs(other Secret) bool {
	same := subtle.ConstantTimeCompare([]byte(s.Expose()), []byte(other.Expose())) == 1
	timed := s.timed == other.timed && s.expires.Equal(other.expires)
	held, bound := s.Bound()
	against, also := other.Bound()
	return same && timed && bound == also && held.Equal(against) && s.named == other.named && s.name == other.name
}

// Matches answers whether presented, such as a token that came with a
// request, is the value. The SHA-256 of each is compared, every byte
// whatever the first difference, so the time taken tells neither where the
// two differ nor how long the value is.
//
// The name and the expiry are not asked, since what was presented has
// neither: whether the secret is still good is [Secret.ExpiredAt]'s to say.
func (s Secret) Matches(presented []byte) bool {
	held := sha256.Sum256([]byte(s.Expose()))
	given := sha256.Sum256(presented)
	return subtle.ConstantTimeCompare(held[:], given[:]) == 1
}

// String is the redaction.
func (s Secret) String() string { return s.Redacted() }

// GoString is the redaction, which %#v shows.
func (s Secret) GoString() string { return s.Redacted() }

// Format writes the redaction for every verb.
func (s Secret) Format(state fmt.State, _ rune) { shown(state, s.Redacted()) }

// MarshalJSON writes the redaction, as a JSON string.
func (s Secret) MarshalJSON() ([]byte, error) { return json.Marshal(s.Redacted()) }

// MarshalText writes the redaction.
func (s Secret) MarshalText() ([]byte, error) { return []byte(s.Redacted()), nil }

// LogValue is the redaction, as log/slog writes a value.
func (s Secret) LogValue() slog.Value { return slog.StringValue(s.Redacted()) }

// MarshalBinary refuses: a secret is not encoded to be read back.
func (s Secret) MarshalBinary() ([]byte, error) { return nil, errEncoded }

// GobEncode refuses, as MarshalBinary does.
func (s Secret) GobEncode() ([]byte, error) { return nil, errEncoded }

// Segment is one piece of a [Text]: plain text, or a secret.
type Segment struct {
	plain  string
	secret Secret
	held   bool
}

// Plain is the segment of plain text text.
func Plain(text string) Segment {
	return Segment{plain: text}
}

// Of is the segment that is secret.
func Of(secret Secret) Segment {
	return Segment{secret: secret, held: true}
}

// Plain is the segment's text, where it is plain.
func (g Segment) Plain() (string, bool) {
	return g.plain, !g.held
}

// Secret is the segment's secret, where it is one.
func (g Segment) Secret() (Secret, bool) {
	return g.secret, g.held
}

// exposed is the segment with its value, for the code that sends it.
func (g Segment) exposed() string {
	if g.held {
		return g.secret.Expose()
	}
	return g.plain
}

// Redacted is the segment as it is shown: its text, or its secret's
// redaction.
func (g Segment) Redacted() string {
	if g.held {
		return g.secret.Redacted()
	}
	return g.plain
}

// String is the segment as it is shown.
func (g Segment) String() string { return g.Redacted() }

// GoString is the segment as it is shown.
func (g Segment) GoString() string { return g.Redacted() }

// Format writes the segment as it is shown, for every verb.
func (g Segment) Format(state fmt.State, _ rune) { shown(state, g.Redacted()) }

// MarshalJSON writes the segment as it is shown, as a JSON string.
func (g Segment) MarshalJSON() ([]byte, error) { return json.Marshal(g.Redacted()) }

// MarshalText writes the segment as it is shown.
func (g Segment) MarshalText() ([]byte, error) { return []byte(g.Redacted()), nil }

// LogValue is the segment as it is shown.
func (g Segment) LogValue() slog.Value { return slog.StringValue(g.Redacted()) }

// MarshalBinary refuses, as a secret's does.
func (g Segment) MarshalBinary() ([]byte, error) { return nil, errEncoded }

// GobEncode refuses, as a secret's does.
func (g Segment) GobEncode() ([]byte, error) { return nil, errEncoded }

// Text is a text that may carry secrets, such as a URL or a header value,
// kept as its pieces: it is shown as the plain pieces with each secret's
// redaction between them, and the text with its values leaves only
// through [Text.Expose]. The zero Text holds nothing.
type Text struct {
	segments []Segment
}

// TextOf is the text of segments, in their order.
func TextOf(segments ...Segment) Text {
	return Text{segments: slices.Clone(segments)}
}

// And is the text followed by the plain text.
func (t Text) And(text string) Text {
	return Text{segments: append(slices.Clip(t.segments), Plain(text))}
}

// AndSecret is the text followed by secret.
func (t Text) AndSecret(secret Secret) Text {
	return Text{segments: append(slices.Clip(t.segments), Of(secret))}
}

// Segments is its pieces, in their order.
func (t Text) Segments() []Segment {
	return slices.Clone(t.segments)
}

// Expose is the text with every secret's value, for the code that sends it
// and nothing else.
func (t Text) Expose() string {
	var exposed strings.Builder
	for _, segment := range t.segments {
		exposed.WriteString(segment.exposed())
	}
	return exposed.String()
}

// Redacted is the text with every secret redacted.
func (t Text) Redacted() string {
	return t.RedactedWith(Secret.Redacted)
}

// RedactedWith is the text with what standIn answers for each secret
// written in its place, and every plain piece as it is.
func (t Text) RedactedWith(standIn func(Secret) string) string {
	var redacted strings.Builder
	for _, segment := range t.segments {
		if segment.held {
			redacted.WriteString(standIn(segment.secret))
		} else {
			redacted.WriteString(segment.plain)
		}
	}
	return redacted.String()
}

// WithoutCredentials is the text of a URL as a log or an error shows it:
// each secret as the bare marker, and then every place a URL can carry a
// credential in withheld, as [WithoutCredentials] withholds them: the whole
// query, the login in front of the host, a fragment of parameters and a
// path segment that is a key.
//
// A piece is plain because the caller called it so, and a URL is where a
// credential is called so by mistake. So a type that holds a URL shows it
// by this, and [Text.Redacted], which writes every plain piece as it is, is
// for a text that is no URL. No secret is written by its name: API_TOKEN in
// a path would read as announcing the segment after it. The text is read as a
// URL whatever it looks like, so one without its scheme loses the same places.
func (t Text) WithoutCredentials() string {
	return standard.urlWithoutCredentials(t.RedactedWith(func(Secret) string { return Redacted }))
}

// Secrets is the secrets of the text, in their order.
func (t Text) Secrets() []Secret {
	var secrets []Secret
	for _, segment := range t.segments {
		if segment.held {
			secrets = append(secrets, segment.secret)
		}
	}
	return secrets
}

// HoldsSecret answers whether any piece of the text is a secret, whatever
// its value.
func (t Text) HoldsSecret() bool {
	return slices.ContainsFunc(t.segments, func(segment Segment) bool { return segment.held })
}

// String is the redacted text.
func (t Text) String() string { return t.Redacted() }

// GoString is the redacted text.
func (t Text) GoString() string { return t.Redacted() }

// Format writes the redacted text, for every verb.
func (t Text) Format(state fmt.State, _ rune) { shown(state, t.Redacted()) }

// MarshalJSON writes the redacted text, as a JSON string.
func (t Text) MarshalJSON() ([]byte, error) { return json.Marshal(t.Redacted()) }

// MarshalText writes the redacted text.
func (t Text) MarshalText() ([]byte, error) { return []byte(t.Redacted()), nil }

// LogValue is the redacted text.
func (t Text) LogValue() slog.Value { return slog.StringValue(t.Redacted()) }

// MarshalBinary refuses, as a secret's does.
func (t Text) MarshalBinary() ([]byte, error) { return nil, errEncoded }

// GobEncode refuses, as a secret's does.
func (t Text) GobEncode() ([]byte, error) { return nil, errEncoded }

// Held is what a type made from a secret embeds, such as a key read from
// one, to be shown only as that secret: every printer and text encoder
// writes the secret's redaction, every binary encoder refuses, and the
// secret leaves only through [Held.ExposeSecret].
//
// A type that embeds it holds nothing else that shows the secret, and
// defines no printer of its own.
type Held struct {
	secret Secret
}

// Hold is what holds secret.
func Hold(secret Secret) Held {
	return Held{secret: secret}
}

// Name is the name of the secret it was made from, where it has one.
func (h Held) Name() (string, bool) { return h.secret.Name() }

// Redacted is how it is shown wherever its secret would be: the redaction
// of the secret it was made from.
func (h Held) Redacted() string { return h.secret.Redacted() }

// ExposeSecret is the secret it holds, for the code that uses it.
func (h Held) ExposeSecret() Secret { return h.secret }

// String is the redaction.
func (h Held) String() string { return h.Redacted() }

// GoString is the redaction.
func (h Held) GoString() string { return h.Redacted() }

// Format writes the redaction, for every verb.
func (h Held) Format(state fmt.State, _ rune) { shown(state, h.Redacted()) }

// MarshalJSON writes the redaction, as a JSON string.
func (h Held) MarshalJSON() ([]byte, error) { return json.Marshal(h.Redacted()) }

// MarshalText writes the redaction.
func (h Held) MarshalText() ([]byte, error) { return []byte(h.Redacted()), nil }

// LogValue is the redaction.
func (h Held) LogValue() slog.Value { return slog.StringValue(h.Redacted()) }

// MarshalBinary refuses, as a secret's does.
func (h Held) MarshalBinary() ([]byte, error) { return nil, errEncoded }

// GobEncode refuses, as a secret's does.
func (h Held) GobEncode() ([]byte, error) { return nil, errEncoded }

// covered is a run of a text that values cover together, taken out as one:
// the bytes it starts at and ends before, and the place, among the secrets
// sorted longest first, of the one it is written as.
type covered struct {
	start, end, rank int
}

// WithoutSecrets is text with the value of each of secrets replaced by what
// standIn answers for it, wherever it stands. A secret whose value is empty
// is passed over.
//
// Where values overlap in the text, two secrets or one secret twice, the run
// they cover together is taken out whole as one stand-in, so no end of either
// is left in clear. It is the stand-in of the longest of them, counted in
// bytes of UTF-8, and of two as long the one handed over first. Values that
// only touch are each taken out on their own. The text is read once, a
// character at a time, and a stand-in is never read again.
func WithoutSecrets(text string, secrets []Secret, standIn func(Secret) string) string {
	held := slices.DeleteFunc(slices.Clone(secrets), func(secret Secret) bool { return secret.Expose() == "" })
	slices.SortStableFunc(held, func(a, b Secret) int { return len(b.Expose()) - len(a.Expose()) })
	var runs []covered
	for at := range text {
		// Sorted longest first, the first value that starts here reaches
		// furthest and is the one to name.
		found := slices.IndexFunc(held, func(secret Secret) bool { return strings.HasPrefix(text[at:], secret.Expose()) })
		if found < 0 {
			continue
		}
		end := at + len(held[found].Expose())
		if len(runs) > 0 && at < runs[len(runs)-1].end {
			last := &runs[len(runs)-1]
			last.end, last.rank = max(last.end, end), min(last.rank, found)
		} else {
			runs = append(runs, covered{start: at, end: end, rank: found})
		}
	}
	var said strings.Builder
	kept := 0
	for _, run := range runs {
		said.WriteString(text[kept:run.start])
		said.WriteString(standIn(held[run.rank]))
		kept = run.end
	}
	said.WriteString(text[kept:])
	return said.String()
}
