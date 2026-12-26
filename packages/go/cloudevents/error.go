package cloudevents

import (
	"encoding/json"
	"errors"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

// The kinds of an [*Error], the names every language shares.
const (
	// KindJSON is a document that is not JSON.
	KindJSON = "json"
	// KindRepeated is an attribute, a member or the media type given twice.
	KindRepeated = "repeated"
	// KindTooLarge is more bytes than are read.
	KindTooLarge = "too_large"
	// KindTooDeep is JSON that nests deeper than is read.
	KindTooDeep = "too_deep"
	// KindTooManyExtensions is more extensions than an event may have.
	KindTooManyExtensions = "too_many_extensions"
	// KindTooManyEvents is more events than a batch may hold.
	KindTooManyEvents = "too_many_events"
	// KindNotAnEvent is an event that is not a JSON object.
	KindNotAnEvent = "not_an_event"
	// KindNotABatch is a batch that is not a JSON array.
	KindNotABatch = "not_a_batch"
	// KindMode is a message in an event format that is not JSON.
	KindMode = "mode"
	// KindMissing is a required attribute that is not there.
	KindMissing = "missing"
	// KindEmpty is an attribute that is empty.
	KindEmpty = "empty"
	// KindSpecVersion is a version that is not 1.0.
	KindSpecVersion = "spec_version"
	// KindName is a name that is no attribute's.
	KindName = "name"
	// KindType is a value of a type its attribute does not have.
	KindType = "type"
	// KindCharacters is a character no attribute may hold.
	KindCharacters = "characters"
	// KindEscape is a header that is not ASCII, or whose escapes write no
	// text.
	KindEscape = "escape"
	// KindURI is an attribute that is no URI, or no reference to one.
	KindURI = "uri"
	// KindMediaType is an attribute that is no media type.
	KindMediaType = "media_type"
	// KindTime is an attribute that is no moment as RFC 3339 writes one.
	KindTime = "time"
	// KindData is data that is not of the kind its media type says it is.
	KindData = "data"
	// KindBothData is an event with both `data` and `data_base64`.
	KindBothData = "both_data"
	// KindBase64 is data that is not in base64.
	KindBase64 = "base64"
	// KindCharset is a text its media type gives another character encoding
	// than UTF-8.
	KindCharset = "charset"
)

// What is said of a text Go holds that is no UTF-8, which the engine would
// be handed with other characters in place of its own: the engine's words
// for the kind.
const (
	saidCharacters = "the attribute holds a character none may hold"
	saidData       = "the data is not of its media type"
)

// Error is why something is no event of CloudEvents 1.0. It holds no value.
type Error struct {
	said *lunarlight.Error
	// Attribute is the attribute it is about, or empty where it is about
	// none whose name can be given.
	Attribute string
	// Event is the place in its batch of the event it is about, the first
	// being 0, or -1 where it is about no batch's.
	Event int
}

// Kind is the name of the kind in every language.
func (e *Error) Kind() string { return e.said.Kind() }

// Error is the engine's words, which quote no value.
func (e *Error) Error() string { return e.said.Error() }

// Unwrap is the engine's failure.
func (e *Error) Unwrap() error { return e.said }

// raised is err as this package answers it: a refusal of the engine's as an
// [*Error], and a request or a fault as it is.
func raised(err error) error {
	var said *lunarlight.Error
	if !errors.As(err, &said) || errors.Is(err, lunarlight.ErrRequest) || errors.Is(err, lunarlight.ErrFault) {
		return err
	}
	detail := said.Detail()
	refused := &Error{said: said, Event: -1}
	refused.Attribute, _ = detail["attribute"].(string)
	if place, ok := detail["event"].(json.Number); ok {
		if event, err := place.Int64(); err == nil {
			refused.Event = int(event)
		}
	}
	return refused
}

// refused is the refusal of kind about attribute that is made here, before
// the engine is handed anything.
func refused(kind, attribute, said string) *Error {
	return &Error{said: lunarlight.NewError(kind, attribute+": "+said, nil), Attribute: attribute, Event: -1}
}
