package cassette

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"slices"
	"unicode/utf8"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/redact"
	"github.com/nightworksio/lunarlight-go/secret"
)

// component is the name the engine carries this package's engine by.
const component = "cassette"

// ReadError is a cassette that cannot be read, by the reader's kind:
// `not_json`, `too_long`, `version` or `invalid`.
type ReadError struct {
	said *lunarlight.Error
	// Meant is the name of the format it most likely meant, where a name is
	// misspelt, and empty otherwise.
	Meant string
}

// Kind is the reader's name for why.
func (e *ReadError) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *ReadError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *ReadError) Unwrap() error { return e.said }

// LeakError is a cassette a credential is still in, by the places it is
// at, each named without the credential. Its kind is `leak`.
type LeakError struct {
	said *lunarlight.Error
	// Places is where each credential is, such as `exchange 0, in the URL`.
	Places []string
}

// Kind is `leak`, the engine's name for the refusal.
func (e *LeakError) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *LeakError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *LeakError) Unwrap() error { return e.said }

// leaked is err as a [*LeakError] where the engine refused a cassette a
// credential is still in, and as it is otherwise.
func leaked(err error) error {
	held, ok := said(err)
	if !ok || held.Kind() != "leak" {
		return err
	}
	listed, _ := held.Detail()["places"].([]any)
	places := make([]string, 0, len(listed))
	for _, place := range listed {
		named, _ := place.(string)
		places = append(places, named)
	}
	return &LeakError{said: held, Places: places}
}

// UnansweredError is a request that went unanswered, by the way it went:
// `unsendable`, `refused`, `unconnected`, `broken` or `timed_out`. A
// client of a recorder answers one to say how a request went unanswered.
type UnansweredError struct {
	kind    string
	message string
}

// NewUnanswered is a request that went unanswered the way kind says.
func NewUnanswered(kind string) *UnansweredError {
	return &UnansweredError{kind: kind, message: "the request went unanswered: " + kind}
}

// Kind is the way it went unanswered.
func (e *UnansweredError) Kind() string { return e.kind }

// Error is the message.
func (e *UnansweredError) Error() string { return e.message }

// unansweredKinds is the ways a request goes unanswered: unsendable, a
// request no client sends, which the recorder refuses before it is sent,
// and the ways a request that was sent fails, which a cassette records as
// the crate's FAILURES and a test holds this list to.
var unansweredKinds = []string{"unsendable", "refused", "unconnected", "broken", "timed_out"}

// said is err as the engine's failure, where it is one.
func said(err error) (*lunarlight.Error, bool) {
	var held *lunarlight.Error
	return held, errors.As(err, &held)
}

// unread is a reader's refusal as a [*ReadError], and any other failure, a
// request or a fault or a call given up, as it is.
func unread(err error) error {
	held, ok := said(err)
	if !ok {
		return err
	}
	switch held.Kind() {
	case lunarlight.Request, lunarlight.Unanswered, lunarlight.Fault:
		return err
	default:
		meant, _ := held.Detail()["meant"].(string)
		return &ReadError{said: held, Meant: meant}
	}
}

// Cassette is recorded HTTP exchanges, read from a file or handed over by a
// recorder.
type Cassette struct {
	handle *native.Handle
}

// read is the cassette text holds, within the limits written.
func read(ctx context.Context, text string, limits map[string]any) (*Cassette, error) {
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		return f.Made("lunarlight_cassette_read", "lunarlight_cassette_free", f.Text(text), f.JSON(limits))
	})
	if err != nil {
		return nil, unread(err)
	}
	return &Cassette{handle: handle}, nil
}

// Read is the cassette the text of a file holds, within the reader's
// limits. It refuses one that cannot be read with a [*ReadError].
func Read(ctx context.Context, text string) (*Cassette, error) {
	return read(ctx, text, map[string]any{})
}

// ReadWithin is [Read] of a file of at most bytes.
func ReadWithin(ctx context.Context, text string, bytes uint64) (*Cassette, error) {
	return read(ctx, text, map[string]any{"bytes": bytes})
}

// Close frees the cassette now, rather than when it is no longer reached.
func (c *Cassette) Close() { c.handle.Close() }

// Exchanges is what it holds, as JSON:
//
//	{ "recorded_at": "2026-12-14T09:00:00Z",
//	  "exchanges": [{ "request": { "method", "url", "headers", "body" },
//	                  "response": { "status", "headers", "body" },
//	                  "latency_ms": 12 }] }
//
// An exchange that went unanswered has `"failure": "<kind>"` in place of
// its response, and beside an `unconnected` one `"unconnected": "timed_out"`
// or `"untrusted"`, why no connection was made, where the file says. A body is `{ "text": "…", "scrubbed": false }`,
// `{ "base64": "…", "scrubbed": false }` where it is not UTF-8, or
// `{ "omitted": "too_long" | "secret" }`, and what the file does not hold
// is null.
func (c *Cassette) Exchanges(ctx context.Context) (json.RawMessage, error) {
	return native.Run(ctx, component, func(f *native.Frame) (json.RawMessage, error) {
		written, err := f.BytesOf("lunarlight_cassette_exchanges", f.Handle(c.handle))
		return json.RawMessage(written), err
	})
}

// Written is the text of its file, as every implementation writes it. It
// refuses, with a [*ReadError], a cassette that holds what no file can: a
// request no client sends.
func (c *Cassette) Written(ctx context.Context) (string, error) {
	text, err := native.Run(ctx, component, func(f *native.Frame) (string, error) {
		return f.TextOf("lunarlight_cassette_written", f.Handle(c.handle))
	})
	return text, unread(err)
}

// Replacement is a secret written as With wherever it stands: an account
// or a name that is not to be written, held as a secret for that reason.
type Replacement struct {
	Secret secret.Secret
	With   string
}

// Renumbering is the ids a scrub renumbers: of Fewest to Most digits, from
// First.
type Renumbering struct {
	Fewest int
	Most   int
	First  uint64
}

// Scrub is what a cassette is scrubbed of, each part left out, empty or
// nil, for what ships: the redactor's Keys and Shapes, none where Shapes is
// empty but not nil; the secrets it is told of, Knowing; the Replacing of
// each secret with a text of its own; the Renumbering of ids; the response
// headers it Keeps beside those that ship; the headers Showing, whose
// values it keeps as they are though their names say they carry a
// credential, as a webhook's signature a replay checks; and the longest
// body it keeps, AtMost bytes. The marker it writes is always a cassette's own.
type Scrub struct {
	Keys        *redact.Keys
	Shapes      []redact.Shape
	Knowing     []secret.Secret
	Replacing   []Replacement
	Renumbering *Renumbering
	Keeping     []string
	Showing     []string
	AtMost      *uint64
}

// written is the scrub as the engine reads it, each secret it names by its
// place among those it adds to secrets.
func (s Scrub) written(secrets *[]secret.Secret) map[string]any {
	rules := map[string]any{}
	if s.Keys != nil {
		rules["keys"] = *s.Keys
	}
	if s.Shapes != nil {
		rules["shapes"] = s.Shapes
	}
	knowing := make([]int, 0, len(s.Knowing))
	for _, held := range s.Knowing {
		knowing = append(knowing, len(*secrets))
		*secrets = append(*secrets, held)
	}
	replacing := make([][2]any, 0, len(s.Replacing))
	for _, one := range s.Replacing {
		replacing = append(replacing, [2]any{len(*secrets), one.With})
		*secrets = append(*secrets, one.Secret)
	}
	written := map[string]any{"rules": rules, "knowing": knowing, "replacing": replacing, "keeping": append([]string{}, s.Keeping...), "showing": append([]string{}, s.Showing...)}
	if s.Renumbering != nil {
		written["renumbering"] = map[string]any{
			"digits": [2]int{s.Renumbering.Fewest, s.Renumbering.Most}, "first": s.Renumbering.First,
		}
	}
	if s.AtMost != nil {
		written["at_most"] = *s.AtMost
	}
	return written
}

// Scrubbed is the cassette, scrubbed by scrub: for one that was recorded
// elsewhere, or before these rules. It refuses one a credential is still
// in with a [*LeakError], and rules that make no redactor with an error of
// their kind.
func (c *Cassette) Scrubbed(ctx context.Context, scrub Scrub) (*Cassette, error) {
	var secrets []secret.Secret
	written := scrub.written(&secrets)
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		return f.Made("lunarlight_cassette_scrubbed", "lunarlight_cassette_free", f.Handle(c.handle), f.JSON(written), lend.Secrets(f, secrets))
	})
	if err != nil {
		return nil, leaked(err)
	}
	return &Cassette{handle: handle}, nil
}

// Request is a request as it is sent: its Method, its URL and Headers,
// each of which may carry a credential, its Body, none where it is nil,
// and whether the body is Sealed, carrying a secret, so that it is not
// recorded.
type Request struct {
	Method  string
	URL     secret.Text
	Headers []secret.Header
	Body    []byte
	Sealed  bool
}

// String names the request by its method and its URL without the URL's
// credentials, as [secret.Text.WithoutCredentials] shows it: a `?token=`
// given as plain text is not shown either.
func (r Request) String() string {
	return r.Method + " " + r.URL.WithoutCredentials()
}

// GoString is as String.
func (r Request) GoString() string { return r.String() }

// Format writes String, whatever the verb.
func (r Request) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, r.String()) }

// MarshalJSON writes String.
func (r Request) MarshalJSON() ([]byte, error) { return json.Marshal(r.String()) }

// LogValue is String.
func (r Request) LogValue() slog.Value { return slog.StringValue(r.String()) }

// form is a body as a cassette writes one: its text, or its bytes in
// base64 where they are not UTF-8.
func form(body []byte) map[string]string {
	if utf8.Valid(body) {
		return map[string]string{"text": string(body)}
	}
	return map[string]string{"base64": base64.StdEncoding.EncodeToString(body)}
}

// written is the request as the engine reads it, each secret by its place
// among those it adds to secrets.
func (r Request) written(secrets *[]secret.Secret) map[string]any {
	headers := make([][2]any, 0, len(r.Headers))
	for _, header := range r.Headers {
		headers = append(headers, [2]any{header.Name, lend.Pieces(header.Value, secrets)})
	}
	written := map[string]any{"method": r.Method, "url": lend.Pieces(r.URL, secrets), "headers": headers, "sealed": r.Sealed}
	if r.Body != nil {
		written["body"] = form(r.Body)
	}
	return written
}

// Response is what a request was answered: its Status, its Headers in their
// order, and its Body, which is nil and not Kept where it was not kept.
type Response struct {
	Status  int
	Headers []lunarlight.Header
	Body    []byte
	Kept    bool
}

// String names the response by its status and the length of its body: a
// header or a body may hold a credential until a cassette of it is scrubbed.
func (r Response) String() string {
	if !r.Kept && r.Body == nil {
		return fmt.Sprintf("Response(%d, a body that was not kept)", r.Status)
	}
	return fmt.Sprintf("Response(%d, %d bytes)", r.Status, len(r.Body))
}

// GoString is as String.
func (r Response) GoString() string { return r.String() }

// Format writes String, whatever the verb.
func (r Response) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, r.String()) }

// MarshalJSON writes String.
func (r Response) MarshalJSON() ([]byte, error) { return json.Marshal(r.String()) }

// LogValue is String.
func (r Response) LogValue() slog.Value { return slog.StringValue(r.String()) }

// response is the response the engine writes.
type response struct {
	Status  int         `json:"status"`
	Headers [][2]string `json:"headers"`
	Body    *kept       `json:"body"`
}

// kept is a body as a cassette writes one: its text, or its bytes, which
// are in Base64.
type kept struct {
	Text   *string `json:"text,omitempty"`
	Base64 []byte  `json:"base64,omitempty"`
}

// read is the response as the caller is handed it.
func (r response) read() (Response, error) {
	made := Response{Status: r.Status, Headers: native.Headers(r.Headers)}
	if r.Body == nil {
		return made, nil
	}
	made.Kept = true
	switch {
	case r.Body.Text != nil:
		made.Body = []byte(*r.Body.Text)
	case r.Body.Base64 != nil:
		made.Body = r.Body.Base64
	default:
		return Response{}, native.Fault("the engine wrote a body that is neither text nor bytes")
	}
	return made, nil
}

// written is the response as the engine reads one from a client.
func (r Response) written() map[string]any {
	written := map[string]any{"status": r.Status, "headers": native.Pairs(r.Headers), "body": nil}
	if r.Kept || r.Body != nil {
		written["body"] = form(r.Body)
	}
	return written
}

// unanswered is a request the engine says went unanswered, as an
// [*UnansweredError], and any other failure as it is.
func unanswered(err error) error {
	held, ok := said(err)
	if !ok || !slices.Contains(unansweredKinds, held.Kind()) {
		return err
	}
	return &UnansweredError{kind: held.Kind(), message: held.Error()}
}
