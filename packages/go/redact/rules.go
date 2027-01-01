package redact

import (
	"context"
	"errors"
	"slices"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// component is the name the engine carries this package's engine by.
const component = "redact"

// Marker is what stands in place of what is removed, unless the rules name
// another.
const Marker = secret.Redacted

// MostValues is how many values a redactor reads of one value, the value
// itself included, before it refuses it with [ErrTooMany].
const MostValues = 1_000_000

// LongestLine is the longest line, in bytes, a [Stream] reads whole unless
// it is told another: a credential in a longer one is redacted where it
// falls within one window.
const LongestLine = 65536

// The kinds of the failures of this package, the names every language
// shares.
const (
	// KindMarker is a marker the redactor cannot have.
	KindMarker = "marker"
	// KindPattern is a shape that cannot be made.
	KindPattern = "pattern"
	// KindKnown is known values too many, or too long, to look for at once.
	KindKnown = "known"
	// KindMarkerKey is a key too short to draw markers with.
	KindMarkerKey = "marker_key"
	// KindReplacement is a text that cannot be written in place of a known
	// value.
	KindReplacement = "replacement"
	// KindTooMany is a value that holds more than [MostValues] values.
	KindTooMany = "too_many"
	// KindLeak is a text that holds a secret a gate was given.
	KindLeak = "leak"
)

// The errors a failure of each kind with nothing more to say is, to
// errors.Is.
var (
	// ErrTooMany is a value that holds more values than a redactor reads.
	ErrTooMany = lunarlight.NewError(KindTooMany, "", nil)
	// ErrLeak is a text that holds a secret the gate was given. Its message
	// names none.
	ErrLeak = lunarlight.NewError(KindLeak, "", nil)
)

// RuleError is rules that cannot be made: a marker the redactor cannot
// have, a shape's pattern that cannot be read, with its name and the
// reason, known values too many or too long to look for at once, a key too
// short to draw markers with, or a text that cannot be written in place of a
// known value.
type RuleError struct {
	said *lunarlight.Error
	// Marker is the marker refused, where the kind is [KindMarker].
	Marker string
	// Name is the shape's name, where the kind is [KindPattern].
	Name string
	// Reason is why the shape cannot be made, where the kind is
	// [KindPattern].
	Reason string
}

// Kind is [KindMarker], [KindPattern], [KindKnown], [KindMarkerKey] or
// [KindReplacement].
func (e *RuleError) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *RuleError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *RuleError) Unwrap() error { return e.said }

// text is what detail says under name, as a text.
func text(detail map[string]any, name string) string {
	said, _ := detail[name].(string)
	return said
}

// raised is err as this package refuses it: a [*RuleError] for rules that
// cannot be made, and the engine's failure otherwise.
func raised(err error) error {
	var said *lunarlight.Error
	if !errors.As(err, &said) {
		return err
	}
	switch said.Kind() {
	case KindMarker, KindPattern, KindKnown, KindMarkerKey, KindReplacement:
		detail := said.Detail()
		return &RuleError{said: said, Marker: text(detail, "marker"), Name: text(detail, "name"), Reason: text(detail, "reason")}
	default:
		return err
	}
}

// Checksum is a sum the characters of a value hold to, asked of what a
// shape's pattern finds.
type Checksum string

// The checksums the engine knows.
const (
	// IBAN is an international bank account number's.
	IBAN Checksum = "iban"
	// BSN is a Dutch citizen service number's.
	BSN Checksum = "bsn"
)

// Keys is which keys of a JSON value, a form or a settings line hold a
// credential, put together in an order of their own: where several hold
// one key, the first names it in the report. The zero Keys holds no key.
type Keys struct {
	pieces []map[string]any
}

// with is the keys and then piece.
func (k Keys) with(pieces ...map[string]any) Keys {
	return Keys{pieces: slices.Concat(k.pieces, pieces)}
}

// NoKeys is no key: a redactor of these redacts by shape and value alone.
func NoKeys() Keys { return Keys{} }

// Credentials is the keys that name a credential, which ship.
func Credentials() Keys { return Keys{}.with(map[string]any{"set": "credentials"}) }

// PrivateContent is the keys that name what a person keeps private, such as
// a file's name, which ship.
func PrivateContent() Keys { return Keys{}.with(map[string]any{"set": "private_content"}) }

// Settings is the keys a settings file names a credential by.
func Settings() Keys { return Keys{}.with(map[string]any{"set": "settings"}) }

// listed is words as a list JSON writes, empty where there are none.
func listed(words []string) []string {
	return append([]string{}, words...)
}

// Named is these keys and every key of names, compared as a key is.
func (k Keys) Named(names ...string) Keys {
	return k.with(map[string]any{"named": listed(names)})
}

// Holding is these keys and every key that holds one of words.
func (k Keys) Holding(words ...string) Keys {
	return k.with(map[string]any{"holding": listed(words)})
}

// Ending is these keys and every key that ends with one of endings.
func (k Keys) Ending(endings ...string) Keys {
	return k.with(map[string]any{"ending": listed(endings)})
}

// And is these keys, and then others.
func (k Keys) And(others Keys) Keys {
	return k.with(others.pieces...)
}

// Holds answers whether one of these keys is name: whether that name alone
// says that what is under it is to be removed, compared as a redactor of
// them compares a key. The value is not asked.
func (k Keys) Holds(ctx context.Context, name string) (bool, error) {
	is, err := native.Run(ctx, component, func(f *native.Frame) (bool, error) {
		if _, err := f.Call("lunarlight_redact_holds", f.JSON(k.written()), f.Text(name), f.OutBool()); err != nil {
			return false, err
		}
		return f.ReadBool()
	})
	return is, raised(err)
}

// written is the keys as the engine reads them.
func (k Keys) written() []map[string]any {
	return append([]map[string]any{}, k.pieces...)
}

// MarshalJSON writes the keys as every language writes a redactor's keys,
// for the rules of another component, such as a cassette's scrub.
func (k Keys) MarshalJSON() ([]byte, error) {
	return native.Marshal(k.written())
}

// Shape is a rule by shape: a pattern whose first group is the credential,
// or the whole match where it has none, checked when it is made.
type Shape struct {
	name    string
	written map[string]any
}

// checked is the shape written, where the engine can make it.
func checked(ctx context.Context, name string, written map[string]any) (Shape, error) {
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		_, err := f.Call("lunarlight_redact_check_shape", f.JSON(written))
		return struct{}{}, err
	})
	if err != nil {
		return Shape{}, raised(err)
	}
	return Shape{name: name, written: written}, nil
}

// NewShape is the shape name of pattern. Each of proofs has to be found in
// what the pattern finds, or that is left, and a checksum is asked of it: no
// proofs, and an empty checksum, ask nothing.
func NewShape(ctx context.Context, name, pattern string, proofs []string, checksum Checksum) (Shape, error) {
	written := map[string]any{"name": name, "pattern": pattern}
	switch len(proofs) {
	case 0:
	case 1:
		written["proof"] = proofs[0]
	default:
		written["proof"] = listed(proofs)
	}
	if checksum != "" {
		written["checksum"] = string(checksum)
	}
	return checked(ctx, name, written)
}

// SegmentAfter is the segment of a URL's path after prefix, as a service
// puts a key there.
func SegmentAfter(ctx context.Context, name, prefix string) (Shape, error) {
	return checked(ctx, name, map[string]any{"name": name, "after": prefix})
}

// Standard is the shapes that ship, in their order: a list that adds to
// them or leaves some out starts from these.
func Standard(ctx context.Context) ([]Shape, error) {
	names, err := native.Run(ctx, component, func(f *native.Frame) ([]string, error) {
		if _, err := f.Call("lunarlight_redact_standard", f.OutBuffer()); err != nil {
			return nil, err
		}
		var names []string
		return names, f.TakeJSON(&names)
	})
	if err != nil {
		return nil, raised(err)
	}
	shapes := make([]Shape, 0, len(names))
	for at, name := range names {
		shapes = append(shapes, Shape{name: name, written: map[string]any{"standard": at}})
	}
	return shapes, nil
}

// Name is what the report counts what it takes out by.
func (s Shape) Name() string { return s.name }

// MarshalJSON writes the shape as every language writes a redactor's
// shape, for the rules of another component, such as a cassette's scrub.
func (s Shape) MarshalJSON() ([]byte, error) {
	return native.Marshal(s.written)
}

// String is the shape's name.
func (s Shape) String() string { return "Shape(" + s.name + ")" }

// Report is how many things each rule took out, by the rule's name.
type Report map[string]int

// counted adds written to report, where there is one.
func counted(report Report, written map[string]int) {
	if report == nil {
		return
	}
	for name, count := range written {
		report[name] += count
	}
}

// rules is what a redactor is made of, as the options set it: what is
// left out is what ships.
type rules struct {
	marker string
	named  bool
	keys   *Keys
	shapes []Shape
	set    bool
	known  []secret.Secret

	// replaced is each text written in place of some known values, and
	// shortestKnown the fewest characters of one that is looked for, where
	// that is set.
	replaced      []replaced
	shortestKnown *uint32

	// references is the keys under which a secret's name is left, where
	// they are set.
	references *Keys
	handed     []secret.Secret

	// markerKey is the key markers are drawn with, where they are.
	markerKey *secret.Secret
}

// replaced is a text and the known values it is written in place of.
type replaced struct {
	text  string
	known []secret.Secret
}

// Option is one rule of a redactor, or of the values [Learned] holds.
type Option func(*rules)

// WithMarker is what stands in place of what is removed: [Marker] unless it
// is set.
func WithMarker(marker string) Option {
	return func(r *rules) { r.marker = marker }
}

// WithNamedKnown writes each known value that has a name as
// [REDACTED:NAME], the name it was learned under, where named is true, so a
// log says which secret was withheld without showing it. A name is shown
// where it is 1 to 64 ASCII letters, digits, "-", "." and "_"; a value of
// any other name, or of none, is written as the marker, and so is a marker
// that stands for known values of different names. A named marker is
// spelled as a secret is shown, whatever the marker, and one already in a
// text is left as it is, as the marker is.
func WithNamedKnown(named bool) Option {
	return func(r *rules) { r.named = named }
}

// WithKeys is the keys whose values are removed: [Credentials] and
// [PrivateContent] unless they are set.
func WithKeys(keys Keys) Option {
	return func(r *rules) { r.keys = &keys }
}

// WithShapes is the shapes whose matches are removed: [Standard] unless
// they are set, and none where they are set to none.
func WithShapes(shapes ...Shape) Option {
	return func(r *rules) { r.shapes, r.set = slices.Clone(shapes), true }
}

// WithKnown is the values to take out wherever they stand, each reported
// by its name where it has one, beside those set before.
func WithKnown(known ...secret.Secret) Option {
	return func(r *rules) { r.known = append(r.known, known...) }
}

// WithKnownAs is values to take out as [WithKnown] does, replaced by
// replacement in place of the marker, as written, beside those set before. One
// that [WithKnown] has too goes as this says. A text that cannot be written is
// refused as [KindReplacement].
func WithKnownAs(replacement string, known ...secret.Secret) Option {
	return func(r *rules) { r.replaced = append(r.replaced, replaced{replacement, slices.Clone(known)}) }
}

// WithShortestKnown looks for no known value of fewer characters than
// shortest: one letter stands for every such letter of a text. Such a value is
// shown wherever it is written, and [Redactor.LeftOut] names each. One of 0
// characters is refused.
func WithShortestKnown(shortest uint32) Option {
	return func(r *rules) { r.shortestKnown = &shortest }
}

// WithReferences is the keys under which a secret's name is left, written
// as [WithKeys] writes them, and with them a marker [REDACTED:NAME] that
// names a secret; none unless it is set, and markers alone where it is set
// to no keys.
//
// A text that tells a person how to set a secret up names it, as
// secret = "NAME", and one that shows a request whose secrets are withheld
// writes "Authorization: Bearer [REDACTED:NAME]". A name is told from a
// value by its form alone, which no random value takes: words of capitals,
// each with digits after it or none, or of digits, joined by "_" and
// beginning with a capital, a word at most 15 long and the name at most
// 64. What else is under one of the keys goes as it would, and so does a
// marker with anything but such a name in it, or glued to what is around
// it. A scheme before a marker, "Bearer" and the others that take one
// word, is left with it.
//
// Name only the keys whose value is a name in what is redacted: under one,
// a password written in capitals would be left as a name is. A known value
// is removed wherever it is, also as a name, and every shape is still
// looked for.
func WithReferences(keys Keys) Option {
	return func(r *rules) { r.references = &keys }
}

// WithHanded is values the caller shows a person on purpose, a token made
// for them or a link signed for them, each left where it stands alone,
// which a key, a shape or a known value would take, beside those set
// before. A redactor's alone: [Learned] refuses them.
//
// Each is matched as it is written, never by a pattern, and left only where
// it stands alone: with no letter, digit or sign that goes on a value
// ("%+-./:@_~", and "=" after it) on either side. Where it is glued to
// more, it is part of another value and goes as that goes. What a rule
// takes within it is left, with the scheme of a header before it
// ("Bearer"), and what a rule takes that reaches past it goes whole. A
// blank value is left out, and so is one of several lines. With a value
// handed, a stream holds back the line that has not ended, as it does with
// keys or shapes.
func WithHanded(handed ...secret.Secret) Option {
	return func(r *rules) { r.handed = append(r.handed, handed...) }
}

// WithMarkerKey draws each marker from the value it stands for, as
// [REDACTED:~1f0c9ae2], so a reader of a log sees that two places held one
// secret.
//
// It is an HMAC under key, cut to 32 bits. Without the key it says nothing
// more, and no guess at a PIN or a password can be tried against it, as one
// can against a plain hash. Whoever holds the key can try them, and so can
// whoever has texts of their own redacted with it and reads what comes out.
//
// The key is 32 bytes or more, and random: bytes of crypto/rand, for one
// process, or a secret the processes share. A shorter one is refused as
// [KindMarkerKey]. What says nothing of sameness is written as the marker:
// a private key that goes on past its line, a line too long to be read, and
// in a value whatever under a key is no text. A known value that
// [WithNamedKnown] names is written by its name.
func WithMarkerKey(key secret.Secret) Option {
	return func(r *rules) { r.markerKey = &key }
}

// written is the rules options set, as the engine reads them, and the
// values they know, which cross as the handles [lend.Secrets]
// lends, each named in the rules by its place.
func written(options []Option) (map[string]any, []secret.Secret) {
	made := rules{marker: Marker}
	for _, option := range options {
		option(&made)
	}
	out := map[string]any{"marker": made.marker, "named_known": made.named}
	if made.keys != nil {
		out["keys"] = made.keys.written()
	}
	if made.set {
		shapes := make([]map[string]any, 0, len(made.shapes))
		for _, shape := range made.shapes {
			shapes = append(shapes, shape.written)
		}
		out["shapes"] = shapes
	}
	var secrets []secret.Secret
	known := make([]int, 0, len(made.known))
	for _, held := range made.known {
		known = append(known, lend.Place(held, &secrets))
	}
	out["known"] = known
	if len(made.replaced) > 0 {
		texts := make([]map[string]any, 0, len(made.replaced))
		for _, one := range made.replaced {
			places := make([]int, 0, len(one.known))
			for _, held := range one.known {
				places = append(places, lend.Place(held, &secrets))
			}
			texts = append(texts, map[string]any{"text": one.text, "known": places})
		}
		out["replaced"] = texts
	}
	if made.shortestKnown != nil {
		out["shortest_known"] = *made.shortestKnown
	}
	if made.references != nil {
		out["references"] = made.references.written()
	}
	if len(made.handed) > 0 {
		handed := make([]int, 0, len(made.handed))
		for _, held := range made.handed {
			handed = append(handed, lend.Place(held, &secrets))
		}
		out["handed"] = handed
	}
	if made.markerKey != nil {
		out["marker_key"] = lend.Place(*made.markerKey, &secrets)
	}
	return out, secrets
}
