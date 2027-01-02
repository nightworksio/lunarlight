package cloudevents_test

import (
	"context"
	"encoding/base64"
	"errors"
	"fmt"
	"net/http"
	"slices"
	"strings"
	"testing"
	"unicode/utf8"

	"github.com/nightworksio/lunarlight-go/cloudevents"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
)

// Every vector of vectors/cloudevents/, answered through this package as the
// crate's own runner answers it. A case's kind is its first two directories.
// An http.Header keeps no order among its names, so the headers of a message
// are compared in the order of their names.

// limits is the limits a vector sets, each the package's own where it sets
// none. A limit of 0 is one that takes none, which this package writes as one
// below zero.
func limits(given map[string]any) cloudevents.Limits {
	set := vectors.Object(given["limits"])
	made := cloudevents.DefaultLimits()
	for name, limit := range map[string]*int{
		"bytes": &made.Bytes, "depth": &made.Depth, "extensions": &made.Extensions, "events": &made.Events,
	} {
		if most, ok := vectors.Int(set[name]); ok {
			*limit = int(most)
			if most == 0 {
				*limit = -1
			}
		}
	}
	return made
}

// options is what a vector's event says beside its id, its source and its
// type.
func options(given map[string]any) ([]cloudevents.Option, error) {
	var said []cloudevents.Option
	for name, option := range map[string]func(string) cloudevents.Option{
		"datacontenttype": cloudevents.WithContentType, "dataschema": cloudevents.WithSchema,
		"subject": cloudevents.WithSubject, "time": cloudevents.WithTime,
	} {
		if text, ok := vectors.Text(given[name]); ok {
			said = append(said, option(text))
		}
	}
	for name, value := range vectors.Object(given["extensions"]) {
		if whole, ok := vectors.Int(value); ok {
			value = whole
		}
		said = append(said, cloudevents.WithExtension(name, value))
	}
	data := vectors.Object(given["data"])
	if text, ok := vectors.Text(data["json"]); ok {
		said = append(said, cloudevents.WithJSON([]byte(text)))
	}
	if text, ok := vectors.Text(data["text"]); ok {
		said = append(said, cloudevents.WithText(text))
	}
	if text, ok := vectors.Text(data["base64"]); ok {
		held, err := base64.StdEncoding.DecodeString(text)
		if err != nil {
			return nil, err
		}
		said = append(said, cloudevents.WithBytes(held))
	}
	return said, nil
}

// event is the event a vector writes as its parts.
func event(given map[string]any) (cloudevents.Event, error) {
	said, err := options(given)
	if err != nil {
		return cloudevents.Event{}, err
	}
	id, _ := vectors.Text(given["id"])
	source, _ := vectors.Text(given["source"])
	eventType, _ := vectors.Text(given["type"])
	return cloudevents.New(context.Background(), id, source, eventType, said...)
}

// written is event as a vector writes it.
func written(event cloudevents.Event) map[string]any {
	parts := map[string]any{"id": event.ID(), "source": event.Source(), "type": event.Type()}
	for name, text := range map[string]string{
		"datacontenttype": event.ContentType(), "dataschema": event.Schema(),
		"subject": event.Subject(), "time": event.Time(),
	} {
		if text != "" {
			parts[name] = text
		}
	}
	if extensions := event.Extensions(); len(extensions) > 0 {
		parts["extensions"] = extensions
	}
	data := event.Data()
	switch data.Kind() {
	case cloudevents.JSON, cloudevents.Text:
		parts["data"] = map[string]any{string(data.Kind()): string(data.Bytes())}
	case cloudevents.Bytes:
		parts["data"] = map[string]any{"base64": base64.StdEncoding.EncodeToString(data.Bytes())}
	case cloudevents.NoData:
	}
	return parts
}

// all is each of events as a vector writes it.
func all(events []cloudevents.Event) []any {
	each := make([]any, 0, len(events))
	for _, event := range events {
		each = append(each, written(event))
	}
	return each
}

// told is refused as a vector writes it.
func told(refused *cloudevents.Error) map[string]any {
	said := map[string]any{"error": refused.Kind()}
	if refused.Attribute != "" {
		said["attribute"] = refused.Attribute
	}
	if refused.Event >= 0 {
		said["event"] = refused.Event
	}
	return said
}

// each is what is answered for each event of a batch, as a vector writes it.
func each(document []byte, given map[string]any) (any, error) {
	judged, err := cloudevents.ReadEachOfBatch(context.Background(), document, limits(given))
	answered := make([]any, 0, len(judged))
	for _, one := range judged {
		if one.Refused != nil {
			answered = append(answered, told(one.Refused))
			continue
		}
		answered = append(answered, map[string]any{"ok": written(one.Event)})
	}
	return answered, err
}

// read is what the message given carries.
func read(given map[string]any, body []byte) (any, error) {
	header := http.Header{}
	pairs, _ := given["headers"].([]any)
	for _, one := range pairs {
		pair, ok := vectors.Texts(one)
		if !ok || len(pair) != 2 {
			return nil, errors.New("a header is a name and a value")
		}
		header[pair[0]] = append(header[pair[0]], pair[1])
	}
	received, err := cloudevents.Read(context.Background(), header, body, limits(given))
	if err != nil {
		return nil, err
	}
	return map[string]any{"mode": string(received.Mode), "events": all(received.Events)}, nil
}

// sent is the message that carries the events of given, as a vector writes
// it.
func sent(given map[string]any) (any, error) {
	list, _ := given["events"].([]any)
	events := make([]cloudevents.Event, 0, len(list))
	for _, one := range list {
		made, err := event(vectors.Object(one))
		if err != nil {
			return nil, err
		}
		events = append(events, made)
	}
	var message cloudevents.Message
	var err error
	switch mode := given["mode"]; {
	case mode == "batched":
		message, err = cloudevents.Batched(context.Background(), events)
	case mode == "binary" && len(events) == 1:
		message, err = cloudevents.Binary(context.Background(), events[0])
	case mode == "structured" && len(events) == 1:
		message, err = cloudevents.Structured(context.Background(), events[0])
	default:
		err = fmt.Errorf("no message %v of %d events", mode, len(events))
	}
	if err != nil {
		return nil, err
	}
	answer := map[string]any{"headers": headers(message.Header)}
	if utf8.Valid(message.Body) {
		answer["body"] = string(message.Body)
	} else {
		answer["body_base64"] = base64.StdEncoding.EncodeToString(message.Body)
	}
	return answer, nil
}

// headers is each header of header, its name in lower case, in the order of
// their names.
func headers(header http.Header) []any {
	pairs := make([][2]string, 0, len(header))
	for name, values := range header {
		for _, value := range values {
			pairs = append(pairs, [2]string{strings.ToLower(name), value})
		}
	}
	return ordered(pairs)
}

// ordered is pairs in the order of their names.
func ordered(pairs [][2]string) []any {
	slices.SortFunc(pairs, func(a, b [2]string) int { return strings.Compare(a[0], b[0]) })
	list := make([]any, 0, len(pairs))
	for _, pair := range pairs {
		list = append(list, []any{pair[0], pair[1]})
	}
	return list
}

// expecting is what a vector expects, the headers of a message in the order
// of their names.
func expecting(expected any) any {
	message, ok := vectors.Object(expected)["ok"].(map[string]any)
	if !ok {
		return expected
	}
	list, ok := message["headers"].([]any)
	if !ok {
		return expected
	}
	pairs := make([][2]string, 0, len(list))
	for _, one := range list {
		if pair, ok := vectors.Texts(one); ok && len(pair) == 2 {
			pairs = append(pairs, [2]string{pair[0], pair[1]})
		}
	}
	message["headers"] = ordered(pairs)
	return expected
}

// answer is what this package answers for the vector of name.
func answer(name string, given map[string]any) (any, error) {
	document, _ := vectors.Body(given, "document")
	switch {
	case strings.HasPrefix(name, "json/read/"):
		event, err := cloudevents.ReadJSON(context.Background(), document, limits(given))
		return written(event), err
	case strings.HasPrefix(name, "json/batch/"):
		events, err := cloudevents.ReadBatch(context.Background(), document, limits(given))
		return all(events), err
	case strings.HasPrefix(name, "json/each/"):
		return each(document, given)
	case strings.HasPrefix(name, "json/write/"):
		made, err := event(vectors.Object(given["event"]))
		if err != nil {
			return nil, err
		}
		text, err := cloudevents.WriteJSON(context.Background(), made)
		return string(text), err
	case strings.HasPrefix(name, "http/read/"):
		body, ok := vectors.Body(given, "body")
		if !ok {
			return nil, errors.New("a message has a body")
		}
		return read(given, body)
	case strings.HasPrefix(name, "http/write/"):
		return sent(given)
	default:
		return nil, errors.New("no kind of case")
	}
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	ran := vectors.AnswerEvery(t, vectors.Shared(t, "cloudevents"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "cloudevents", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(one.Name, given)
		var refused *cloudevents.Error
		if errors.As(err, &refused) {
			return expected, told(refused), nil
		}
		return expecting(expected), map[string]any{"ok": answered}, err
	})
	if ran != 190 {
		t.Errorf("%d vectors were answered, and there are 190", ran)
	}
}
