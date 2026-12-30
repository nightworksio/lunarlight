package cloudevents

import (
	"context"
	"encoding/base64"
	"fmt"
	"io"
	"log/slog"
	"maps"
	"net/http"
	"slices"
	"strings"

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
	message, err := native.Run(ctx, component, func(f *native.Frame) (Message, error) {
		_, err := f.Call("lunarlight_cloudevents_message", f.Text(string(mode)), f.JSON(written), f.OutBuffer())
		if err != nil {
			return Message{}, err
		}
		var sent struct {
			Headers [][2]string `json:"headers"`
			Body    string      `json:"body"`
		}
		if err := f.TakeJSON(&sent); err != nil {
			return Message{}, err
		}
		body, err := base64.StdEncoding.DecodeString(sent.Body)
		if err != nil {
			return Message{}, native.Fault("the engine answered a body that is not base64")
		}
		message := Message{Header: http.Header{}, Body: body}
		for _, header := range sent.Headers {
			message.Header.Add(header[0], header[1])
		}
		return message, nil
	})
	return message, raised(err)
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
	received, err := native.Run(ctx, component, func(f *native.Frame) (Received, error) {
		_, err := f.Call("lunarlight_cloudevents_received", f.JSON(own), f.Bytes(body), f.JSON(limits.bounded()), f.OutBuffer())
		if err != nil {
			return Received{}, err
		}
		var read struct {
			Mode   Mode    `json:"mode"`
			Events []parts `json:"events"`
		}
		if err := f.TakeJSON(&read); err != nil {
			return Received{}, err
		}
		received := Received{Mode: read.Mode, Events: make([]Event, 0, len(read.Events))}
		for _, event := range read.Events {
			received.Events = append(received.Events, eventOf(event))
		}
		return received, nil
	})
	return received, raised(err)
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
