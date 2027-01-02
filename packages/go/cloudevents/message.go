package cloudevents

import (
	"context"
	"fmt"
	"io"
	"log/slog"
	"maps"
	"net/http"
	"slices"
	"strings"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

const (
	// EventJSON is the media type of one event in JSON.
	EventJSON = "application/cloudevents+json"
	// BatchJSON is the media type of a batch of events in JSON.
	BatchJSON = "application/cloudevents-batch+json"
	// HeaderPrefix is what the header of an attribute starts with.
	HeaderPrefix = "ce-"

	// contentType is the header that is the media type of a body.
	contentType = "content-type"
)

// Mode is how a message carries events.
type Mode string

// The modes.
const (
	// BinaryMode is one event, its attributes in headers and its data the
	// body.
	BinaryMode Mode = "binary"
	// StructuredMode is one event, whole in the body as a document.
	StructuredMode Mode = "structured"
	// BatchedMode is any number of events, in the body as one document. A
	// sender uses it only where its receiver asked for it.
	BatchedMode Mode = "batched"
)

// Message is the Header and the Body that carry events, for a request or a
// response alike. Both are fields to be sent, so whatever holds a message in
// a field that is not exported shows them where it is printed.
type Message struct {
	Header http.Header
	Body   []byte
}

// String names its headers and the length of its body, and shows no value.
func (m Message) String() string {
	names := slices.Sorted(maps.Keys(m.Header))
	return fmt.Sprintf("Message(header=[%s], %d bytes)", strings.Join(names, " "), len(m.Body))
}

// GoString is as String.
func (m Message) GoString() string { return m.String() }

// Format writes String, whatever the verb.
func (m Message) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, m.String()) }

// LogValue is String.
func (m Message) LogValue() slog.Value { return slog.StringValue(m.String()) }

// Binary is event in the binary mode. It refuses with an [*Error] of
// [KindMode] data whose media type is an event format's, which would be read
// as the event, and of [KindCharset] data that is a text whose media type
// names a character encoding other than UTF-8.
func Binary(ctx context.Context, event Event) (Message, error) {
	return messageOf(ctx, BinaryMode, event)
}

// Structured is event in the structured mode: the document it writes in the
// body.
func Structured(ctx context.Context, event Event) (Message, error) {
	return messageOf(ctx, StructuredMode, event)
}

// Batched is events in the batched mode, which is sent only to a receiver
// that asked for batches.
func Batched(ctx context.Context, events []Event) (Message, error) {
	return messageOf(ctx, BatchedMode, events...)
}

// messageOf is the message of mode that carries events.
func messageOf(ctx context.Context, mode Mode, events ...Event) (Message, error) {
	written := make([]parts, 0, len(events))
	for _, event := range events {
		written = append(written, event.parts())
	}
	type message struct {
		Headers [][2]string `json:"headers"`
		Body    []byte      `json:"body"`
	}
	sent, err := native.Run(ctx, component, func(f *native.Frame) (message, error) {
		return native.JSONOf[message](f, "lunarlight_cloudevents_message", f.Text(string(mode)), f.JSON(written))
	})
	if err != nil {
		return Message{}, raised(err)
	}
	made := Message{Header: http.Header{}, Body: sent.Body}
	for _, header := range sent.Headers {
		made.Header.Add(header[0], header[1])
	}
	return made, nil
}

// WriteJSON is event as a JSON document, compact.
func WriteJSON(ctx context.Context, event Event) ([]byte, error) {
	message, err := Structured(ctx, event)
	return message.Body, err
}

// WriteBatch is events as the JSON document of a batch.
func WriteBatch(ctx context.Context, events []Event) ([]byte, error) {
	message, err := Batched(ctx, events)
	return message.Body, err
}

// Received is what a message carried: the Mode it was in, and its Events,
// one unless they came as a batch.
type Received struct {
	Mode   Mode
	Events []Event
}

// Read is the events of the message whose headers are header and whose body
// is body, a request's or a response's, in whichever mode it is, read within
// limits. It refuses with an [*Error] what is no event and what is past a
// limit.
//
// A header that is none of an event's is passed over and never handed to the
// engine, since it may hold a credential.
func Read(ctx context.Context, header http.Header, body []byte, limits Limits) (Received, error) {
	own := [][2]string{}
	for _, name := range slices.Sorted(maps.Keys(header)) {
		lower := strings.ToLower(name)
		if lower != contentType && !strings.HasPrefix(lower, HeaderPrefix) {
			continue
		}
		for _, value := range header[name] {
			own = append(own, [2]string{name, value})
		}
	}
	type message struct {
		Mode   Mode    `json:"mode"`
		Events []parts `json:"events"`
	}
	read, err := native.Run(ctx, component, func(f *native.Frame) (message, error) {
		return native.JSONOf[message](f, "lunarlight_cloudevents_received", f.JSON(own), f.Bytes(body), f.JSON(limits.bounded()))
	})
	if err != nil {
		return Received{}, raised(err)
	}
	received := Received{Mode: read.Mode, Events: make([]Event, 0, len(read.Events))}
	for _, event := range read.Events {
		received.Events = append(received.Events, eventOf(event))
	}
	return received, nil
}

// ReadJSON is the event document writes in JSON, read within limits. It
// refuses as [Read].
func ReadJSON(ctx context.Context, document []byte, limits Limits) (Event, error) {
	received, err := Read(ctx, http.Header{"Content-Type": {EventJSON}}, document, limits)
	if err != nil {
		return Event{}, err
	}
	return received.Events[0], nil
}

// ReadBatch is the events of the batch document writes in JSON, in their
// order, read within limits, whole or not at all. It refuses as [Read].
func ReadBatch(ctx context.Context, document []byte, limits Limits) ([]Event, error) {
	received, err := Read(ctx, http.Header{"Content-Type": {BatchJSON}}, document, limits)
	return received.Events, err
}

// Judged is what is answered for one event of a batch: the Event, or why it
// is none as Refused, which is nil where it is one.
type Judged struct {
	Event   Event
	Refused *Error
}

// judgement is what the engine writes of one event of a batch: its parts, or
// why it is none.
type judgement struct {
	Event   *parts `json:"event,omitempty"`
	Refused *struct {
		Kind    string         `json:"kind"`
		Message string         `json:"message"`
		Detail  map[string]any `json:"detail"`
	} `json:"refused,omitempty"`
}

// judged is each of read, in its order. One that is neither an event nor
// refused is a fault, and never an event that says nothing.
func judged(read []judgement) ([]Judged, error) {
	events := make([]Judged, 0, len(read))
	for _, one := range read {
		switch {
		case one.Refused != nil:
			said := one.Refused
			events = append(events, Judged{Refused: of(lunarlight.NewError(said.Kind, said.Message, said.Detail))})
		case one.Event != nil:
			events = append(events, Judged{Event: eventOf(*one.Event)})
		default:
			return nil, native.Fault("the engine answered an event of a batch with neither its parts nor why it is none")
		}
	}
	return events, nil
}

// ReadEachOfBatch is what is answered for each event of the batch document
// writes in JSON, in their order, read within limits: one that is none costs
// no other. It refuses as [Read] where there is no batch to read events from,
// as the document is too large, no JSON around its events or no array, or has
// more events than the limits allow.
func ReadEachOfBatch(ctx context.Context, document []byte, limits Limits) ([]Judged, error) {
	type batch struct {
		Events []judgement `json:"events"`
	}
	read, err := native.Run(ctx, component, func(f *native.Frame) (batch, error) {
		return native.JSONOf[batch](f, "lunarlight_cloudevents_each", f.Bytes(document), f.JSON(limits.bounded()))
	})
	if err != nil {
		return nil, raised(err)
	}
	return judged(read.Events)
}
