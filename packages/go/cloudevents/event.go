package cloudevents

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"log/slog"
	"maps"
	"math"
	"slices"
	"strconv"
	"strings"
	"unicode/utf8"

	"github.com/nightworksio/lunarlight-go/internal/native"
)

// component is the name the engine carries this package's engine by.
const component = "cloudevents"

// SpecVersion is the version of the specification an event is written as.
const SpecVersion = "1.0"

// Limits is how much of what somebody else sent is read: the Bytes of a
// document, or of a message with its attributes, the Depth its JSON nests
// to, the Extensions of one event and the Events of a batch.
//
// A field left zero is the default, which [DefaultLimits] gives, so the zero
// Limits is every default. A limit below zero takes none.
type Limits struct {
	Bytes      int `json:"bytes"`
	Depth      int `json:"depth"`
	Extensions int `json:"extensions"`
	Events     int `json:"events"`
}

// DefaultLimits is the crate's own limits: 1 MiB, 128 levels, 64 extensions
// and 1000 events.
func DefaultLimits() Limits {
	return Limits{Bytes: 1 << 20, Depth: 128, Extensions: 64, Events: 1000}
}

// bounded is l as the engine is handed it, each field left zero its default.
func (l Limits) bounded() Limits {
	defaults := DefaultLimits()
	return Limits{
		Bytes:      bounded(l.Bytes, defaults.Bytes),
		Depth:      bounded(l.Depth, defaults.Depth),
		Extensions: bounded(l.Extensions, defaults.Extensions),
		Events:     bounded(l.Events, defaults.Events),
	}
}

// bounded is limit as the engine counts, in 32 bits: one past them is more
// than it could hold, and so the most there is, and one below zero is none.
// A limit of zero is the one there is by default.
func bounded(limit, byDefault int) int {
	if limit == 0 {
		return byDefault
	}
	return min(max(limit, 0), math.MaxInt32)
}

// DataKind is what an event's data is.
type DataKind string

// The kinds of data.
const (
	// NoData is an event that has none.
	NoData DataKind = ""
	// JSON is a value of JSON, as the text that writes it.
	JSON DataKind = "json"
	// Text is a text of another media type.
	Text DataKind = "text"
	// Bytes is bytes.
	Bytes DataKind = "bytes"
)

// Data is what an event is about. The zero Data is none.
//
// What it holds is in a function's closure rather than in a field: fmt calls
// no method of a value in a field that is not exported, and walks its fields
// instead, which are then a kind and no more.
type Data struct {
	kind DataKind
	held func() string
}

// dataOf is the data of kind that is held.
func dataOf(kind DataKind, held string) Data {
	return Data{kind: kind, held: func() string { return held }}
}

// text is what it holds, which is nothing where it is none.
func (d Data) text() string {
	if d.held == nil {
		return ""
	}
	return d.held()
}

// Kind is what it is.
func (d Data) Kind() DataKind { return d.kind }

// Bytes is its bytes, a text's and a value of JSON's in UTF-8, as its
// producer wrote them.
func (d Data) Bytes() []byte { return []byte(d.text()) }

// String names its kind and its length, and shows nothing of it.
func (d Data) String() string {
	if d.kind == NoData {
		return "Data(none)"
	}
	return "Data(" + string(d.kind) + ", " + strconv.Itoa(len(d.text())) + " bytes)"
}

// GoString is as String.
func (d Data) GoString() string { return d.String() }

// Format writes String, whatever the verb.
func (d Data) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, d.String()) }

// payload is data as the engine writes it, under one of the names below.
type payload map[string]string

// The names the engine writes data under: the text of a value of JSON, a
// text, and bytes in base64.
const (
	inJSON   = "json"
	inText   = "text"
	inBase64 = "base64"
)

// parts is an event as the engine reads and writes one.
type parts struct {
	ID          string         `json:"id"`
	Source      string         `json:"source"`
	Type        string         `json:"type"`
	ContentType *string        `json:"datacontenttype,omitempty"`
	Schema      *string        `json:"dataschema,omitempty"`
	Subject     *string        `json:"subject,omitempty"`
	Time        *string        `json:"time,omitempty"`
	Extensions  map[string]any `json:"extensions,omitempty"`
	Data        payload        `json:"data,omitempty"`
}

// Event is an event of CloudEvents 1.0, made with [New] or read. It is
// never changed.
//
// Its parts are in a function's closure rather than in a field, for a
// printer that walks the fields of whatever holds an event ([Data]).
type Event struct {
	held func() parts
}

// parts is what it is made of, which is nothing for the zero Event.
func (e Event) parts() parts {
	if e.held == nil {
		return parts{}
	}
	return e.held()
}

// Option is one more thing an event says, as [New] is handed it.
type Option func(*parts)

// WithContentType is the media type of the event's data. Data that is JSON
// need not say one.
func WithContentType(media string) Option {
	return func(p *parts) { p.ContentType = &media }
}

// WithSchema is the schema the event's data is as: an absolute URI with no
// fragment.
func WithSchema(schema string) Option {
	return func(p *parts) { p.Schema = &schema }
}

// WithSubject is the thing of its source the event is about.
func WithSubject(subject string) Option {
	return func(p *parts) { p.Subject = &subject }
}

// WithTime is when the event happened, written as RFC 3339 writes a moment,
// as `moment.Format(time.RFC3339Nano)` does.
func WithTime(moment string) Option {
	return func(p *parts) { p.Time = &moment }
}

// WithExtension is the extension name, a bool, an integer of 32 bits or a
// string.
func WithExtension(name string, value any) Option {
	return func(p *parts) {
		if p.Extensions == nil {
			p.Extensions = map[string]any{}
		}
		p.Extensions[name] = value
	}
}

// WithJSON is data that is the value of JSON text writes, which is passed on
// byte for byte.
func WithJSON(text []byte) Option {
	held := string(text)
	return func(p *parts) { p.Data = payload{inJSON: held} }
}

// WithText is data that is text, of the media type the event says.
func WithText(text string) Option {
	return func(p *parts) { p.Data = payload{inText: text} }
}

// WithBytes is data that is the bytes held.
func WithBytes(held []byte) Option {
	encoded := base64.StdEncoding.EncodeToString(held)
	return func(p *parts) { p.Data = payload{inBase64: encoded} }
}

// New is the event id of source, a reference to a URI that says where it
// happened, of the type eventType, which says what happened, with what each
// of options says. It refuses with an [*Error] an attribute that is not to
// its rule, and data that is not of its media type.
func New(ctx context.Context, id, source, eventType string, options ...Option) (Event, error) {
	made := parts{ID: id, Source: source, Type: eventType}
	for _, option := range options {
		option(&made)
	}
	if err := made.legible(); err != nil {
		return Event{}, err
	}
	event, err := native.Run(ctx, component, func(f *native.Frame) (Event, error) {
		if _, err := f.Call("lunarlight_cloudevents_checked", f.JSON(made), f.OutBuffer()); err != nil {
			return Event{}, err
		}
		var checked parts
		if err := f.TakeJSON(&checked); err != nil {
			return Event{}, err
		}
		return eventOf(checked), nil
	})
	return event, raised(err)
}

// legible refuses a text that is no UTF-8, which encoding/json would write
// as another one. An extension of no type an extension has is left for the
// engine to refuse, as null: encoding/json would write a whole float as an
// integer, and bytes as a text.
func (p *parts) legible() error {
	texts := []struct {
		name string
		text *string
	}{
		{"id", &p.ID}, {"source", &p.Source}, {"type", &p.Type}, {"datacontenttype", p.ContentType},
		{"dataschema", p.Schema}, {"subject", p.Subject}, {"time", p.Time},
	}
	for _, one := range texts {
		if one.text != nil && !utf8.ValidString(*one.text) {
			return refused(KindCharacters, one.name, kindCharacters())
		}
	}
	for _, name := range slices.Sorted(maps.Keys(p.Extensions)) {
		switch value := p.Extensions[name].(type) {
		case bool, int, int8, int16, int32, int64, uint, uint8, uint16, uint32, uint64:
		case string:
			if !utf8.ValidString(value) {
				return refused(KindCharacters, name, kindCharacters())
			}
		default:
			p.Extensions[name] = nil
		}
	}
	for _, held := range p.Data {
		if !utf8.ValidString(held) {
			return refused(KindData, "data", kindData())
		}
	}
	return nil
}

// eventOf is the event the engine answered as read, each whole number of its
// extensions an int32.
func eventOf(read parts) Event {
	for name, value := range read.Extensions {
		if number, ok := value.(json.Number); ok {
			whole, _ := strconv.ParseInt(number.String(), 10, 32)
			read.Extensions[name] = int32(whole)
		}
	}
	return Event{held: func() parts { return read }}
}

// ID is what tells it from every other event of its source.
func (e Event) ID() string { return e.parts().ID }

// Source is where it happened: a reference to a URI.
func (e Event) Source() string { return e.parts().Source }

// Type is what happened.
func (e Event) Type() string { return e.parts().Type }

// ContentType is the media type of its data, or empty where it says none:
// data that is JSON is then `application/json`.
func (e Event) ContentType() string { return said(e.parts().ContentType) }

// Schema is the schema its data is as, or empty where it says none.
func (e Event) Schema() string { return said(e.parts().Schema) }

// Subject is the thing of its source it is about, or empty where it says
// none.
func (e Event) Subject() string { return said(e.parts().Subject) }

// Time is when it happened, as RFC 3339 writes a moment and as its producer
// wrote it, or empty where it says none.
func (e Event) Time() string { return said(e.parts().Time) }

// said is the text of an attribute, or empty where the event has none: no
// attribute there is is empty.
func said(text *string) string {
	if text == nil {
		return ""
	}
	return *text
}

// Extension is the extension name, a bool, an int32 or a string, or nil
// where it has none of that name.
func (e Event) Extension(name string) any { return e.parts().Extensions[name] }

// Extensions is every extension by its name, one nobody here knows among
// them.
func (e Event) Extensions() map[string]any { return maps.Clone(e.parts().Extensions) }

// Data is its data.
func (e Event) Data() Data {
	if text, ok := e.parts().Data[inJSON]; ok {
		return dataOf(JSON, text)
	}
	if text, ok := e.parts().Data[inText]; ok {
		return dataOf(Text, text)
	}
	if encoded, ok := e.parts().Data[inBase64]; ok {
		decoded, _ := base64.StdEncoding.DecodeString(encoded)
		return dataOf(Bytes, string(decoded))
	}
	return Data{}
}

// String names its id, its type, its extensions and its data, and shows no
// value beside the first two: a source and an extension may hold a login,
// and the data anything.
func (e Event) String() string {
	names := slices.Sorted(maps.Keys(e.parts().Extensions))
	return fmt.Sprintf("Event(id=%q, type=%q, extensions=[%s], %s)",
		e.parts().ID, e.parts().Type, strings.Join(names, " "), e.Data())
}

// GoString is as String.
func (e Event) GoString() string { return e.String() }

// Format writes String, whatever the verb.
func (e Event) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, e.String()) }

// LogValue is String.
func (e Event) LogValue() slog.Value { return slog.StringValue(e.String()) }
