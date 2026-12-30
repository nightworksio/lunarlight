package trace

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"strconv"

	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// errEncoded is what every binary encoder is answered: an endpoint and an
// export hold secrets, which are not written out to be read back.
var errEncoded = errors.New("trace: an endpoint and an export hold secrets, and are not encoded")

// SecretHeader is a header each request to a collector carries, its value
// a secret.
type SecretHeader struct {
	Name  string
	Value secret.Secret
}

// Endpoint is a collector's address for one signal, how what is sent to
// it is written, and the headers each request to it carries. The whole
// address and every header's value are secrets, which the engine holds:
// it shows its encoding and its host alone, wherever it is shown.
//
// One whose address or header is bound to other hosts than the collector's
// is refused as it is made, with a [*lunarlight.Error] of kind `misdirected`
// that names the secret and the host: an export goes to whoever sends it
// with all it carries.
type Endpoint struct {
	handle   *native.Handle
	encoding Encoding
	host     string
}

// JSONEndpoint is the collector at url, the whole address what is held is
// posted to as OTLP in JSON, each request carrying headers.
func JSONEndpoint(ctx context.Context, url secret.Secret, headers ...SecretHeader) (*Endpoint, error) {
	return newEndpoint(ctx, JSON, url, "", headers)
}

// ProtobufEndpoint is the collector at url, posted to as OTLP in binary
// protobuf, each request carrying headers.
func ProtobufEndpoint(ctx context.Context, url secret.Secret, headers ...SecretHeader) (*Endpoint, error) {
	return newEndpoint(ctx, Protobuf, url, "", headers)
}

// GRPCEndpoint is the collector at origin, sent signal over gRPC to the
// path of its service, each request carrying headers.
func GRPCEndpoint(ctx context.Context, origin secret.Secret, signal Signal, headers ...SecretHeader) (*Endpoint, error) {
	return newEndpoint(ctx, GRPC, origin, signal, headers)
}

// made is an endpoint as the engine made it.
type made struct {
	handle *native.Handle
	host   string
}

// newEndpoint is the endpoint of encoding at url, for signal where it is
// sent over gRPC, its address and each header lent as a secret's handle.
func newEndpoint(ctx context.Context, encoding Encoding, url secret.Secret, signal Signal, headers []SecretHeader) (*Endpoint, error) {
	var secrets []secret.Secret
	given := map[string]any{"encoding": string(encoding)}
	given["url"] = []map[string]any{{"secret": lend.Place(url, &secrets)}}
	named := make([][2]any, 0, len(headers))
	for _, header := range headers {
		named = append(named, [2]any{header.Name, lend.Place(header.Value, &secrets)})
	}
	given["headers"] = named
	if signal != "" {
		given["signal"] = string(signal)
	}
	held, err := native.Run(ctx, component, func(f *native.Frame) (made, error) {
		if _, err := f.Call("lunarlight_trace_endpoint_new", f.JSON(given), lend.Secrets(f, secrets), f.OutHandle()); err != nil {
			return made{}, err
		}
		handle, err := f.TakeHandle("lunarlight_trace_endpoint_free")
		if err != nil {
			return made{}, err
		}
		if _, err := f.Call("lunarlight_trace_endpoint_host", f.Handle(handle), f.OutBuffer()); err != nil {
			f.Free(handle)
			return made{}, err
		}
		host, err := f.TakeText()
		return made{handle: handle, host: host}, err
	})
	if err != nil {
		return nil, raised(err)
	}
	return &Endpoint{handle: held.handle, encoding: encoding, host: held.host}, nil
}

// held is the endpoint's handle, nil where there is no endpoint, which a
// call refuses.
func (e *Endpoint) held() *native.Handle {
	if e == nil {
		return nil
	}
	return e.handle
}

// Encoding is how what is sent to it is written.
func (e *Endpoint) Encoding() Encoding { return e.encoding }

// Host is the host its address names, without its port.
func (e *Endpoint) Host() string { return e.host }

// Close frees the endpoint now, rather than when it is no longer reached.
func (e *Endpoint) Close() { e.held().Close() }

// String names the endpoint by its encoding and its host.
func (e *Endpoint) String() string {
	if e == nil {
		return "Endpoint(<nil>)"
	}
	return "Endpoint(" + string(e.encoding) + ", " + e.host + ")"
}

// GoString is as String.
func (e *Endpoint) GoString() string { return e.String() }

// Format writes String, whatever the verb.
func (e *Endpoint) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, e.String()) }

// MarshalJSON writes String.
func (e *Endpoint) MarshalJSON() ([]byte, error) { return json.Marshal(e.String()) }

// LogValue is String.
func (e *Endpoint) LogValue() slog.Value { return slog.StringValue(e.String()) }

// GobEncode refuses: the endpoint holds secrets.
func (e *Endpoint) GobEncode() ([]byte, error) { return nil, errEncoded }

// ExportHeader is a header of an export's request, its value a text that
// may hold a secret.
type ExportHeader struct {
	Name  string
	Value secret.Text
}

// Export is records taken from a tracer, a meter or a logger, written as
// the request that sends them: its address a secret, and each header that
// holds a secret a text of it. It shows what and how many it sends, and
// its host, wherever it is shown. Each secret has its name and the hosts it
// was bound to, so a client that is led elsewhere can refuse to take it
// there.
type Export struct {
	signal  Signal
	records int
	host    string
	method  string
	url     secret.Secret
	headers []ExportHeader
	body    []byte
	most    int
	limited bool
}

// request is an export's request as the engine writes it: the address and
// each header's value a text, or the place of the secret it is.
type request struct {
	Method  string               `json:"method"`
	URL     json.RawMessage      `json:"url"`
	Headers [][2]json.RawMessage `json:"headers"`
	Most    *int                 `json:"most"`
}

// handedOver is an export as the engine handed it over: what it sends, and
// the request that sends it, its secrets not yet a [secret.Secret] each.
type handedOver struct {
	export  *Export
	said    request
	secrets []crossed
}

// made is the export, each secret its request names under its name and
// bound to the hosts it was: whoever sends it may be led elsewhere by its
// answer. A list of hosts is read by the engine, so it is made once the
// call that took the export has ended.
func (h *handedOver) made(ctx context.Context) (*Export, error) {
	secrets := make([]secret.Secret, 0, len(h.secrets))
	for _, one := range h.secrets {
		held, err := one.secret(ctx)
		if err != nil {
			return nil, err
		}
		secrets = append(secrets, held)
	}
	return h.export, h.export.read(h.said, secrets)
}

// crossed is a secret as the engine handed it over.
type crossed struct {
	value string
	name  string
	named bool
	bound *hostsOf
}

// hostsOf is the hosts a secret is bound to, as the engine writes them.
type hostsOf struct {
	Hosts []string `json:"hosts"`
	Plain bool     `json:"plain"`
}

// secret is the secret, with its name and its hosts.
func (c crossed) secret(ctx context.Context) (secret.Secret, error) {
	held := secret.New(c.value)
	if c.named {
		held = secret.NewNamed(c.name, c.value)
	}
	if c.bound == nil {
		return held, nil
	}
	hosts, err := secret.NewBound(ctx, c.bound.Hosts...)
	if err != nil {
		return secret.Secret{}, err
	}
	if c.bound.Plain {
		hosts = hosts.OverPlain()
	}
	return held.BoundTo(hosts), nil
}

// exported is the export the engine handed as held, which it frees: each
// secret its request names exposed, and nothing of it left in the engine.
func exported(f *native.Frame, held *native.Handle) (*handedOver, error) {
	defer f.Free(held)
	export := &Export{}
	if _, err := f.Call("lunarlight_trace_export_signal", f.Handle(held), f.OutStr()); err != nil {
		return nil, err
	}
	signal, err := f.ReadStr()
	if err != nil {
		return nil, err
	}
	export.signal = Signal(signal)
	if _, err := f.Call("lunarlight_trace_export_records", f.Handle(held), f.OutSize()); err != nil {
		return nil, err
	}
	records, err := f.ReadSize()
	if err != nil {
		return nil, err
	}
	export.records = int(records)
	if _, err := f.Call("lunarlight_trace_export_host", f.Handle(held), f.OutBuffer()); err != nil {
		return nil, err
	}
	if export.host, err = f.TakeText(); err != nil {
		return nil, err
	}
	if _, err := f.Call("lunarlight_trace_export_body", f.Handle(held), f.OutBuffer()); err != nil {
		return nil, err
	}
	body, err := f.TakeWhole()
	if err != nil {
		return nil, err
	}
	export.body = append([]byte{}, body...)
	secrets, err := exposed(f, held)
	if err != nil {
		return nil, err
	}
	if _, err := f.Call("lunarlight_trace_export_request", f.Handle(held), f.OutBuffer()); err != nil {
		return nil, err
	}
	var said request
	if err := f.TakeJSON(&said); err != nil {
		return nil, err
	}
	return &handedOver{export: export, said: said, secrets: secrets}, nil
}

// exposed is each secret the export held names, in its place.
func exposed(f *native.Frame, held *native.Handle) ([]crossed, error) {
	if _, err := f.Call("lunarlight_trace_export_secrets", f.Handle(held), f.OutSize()); err != nil {
		return nil, err
	}
	count, err := f.ReadSize()
	if err != nil {
		return nil, err
	}
	secrets := make([]crossed, 0, count)
	for place := range count {
		if _, err := f.Call("lunarlight_trace_export_secret", f.Handle(held), f.U32(place), f.OutHandle()); err != nil {
			return nil, err
		}
		lent, err := f.TakeHandle("lunarlight_secret_free")
		if err != nil {
			return nil, err
		}
		one, err := cross(f, lent)
		f.Free(lent)
		if err != nil {
			return nil, err
		}
		secrets = append(secrets, one)
	}
	return secrets, nil
}

// cross is the secret lent, with its name and the hosts it is bound to.
func cross(f *native.Frame, lent *native.Handle) (crossed, error) {
	name, named, err := optional(f, "lunarlight_secret_name", lent)
	if err != nil {
		return crossed{}, err
	}
	written, tied, err := optional(f, "lunarlight_secret_bound", lent)
	if err != nil {
		return crossed{}, err
	}
	var bound *hostsOf
	if tied {
		bound = &hostsOf{}
		if err := native.Unmarshal([]byte(written), bound); err != nil {
			return crossed{}, err
		}
	}
	if _, err := f.Call("lunarlight_secret_expose", f.Handle(lent), f.OutBuffer()); err != nil {
		return crossed{}, err
	}
	value, err := f.TakeText()
	return crossed{value: value, name: name, named: named, bound: bound}, err
}

// optional is what the engine's function named says of the secret lent, and
// whether it says anything.
func optional(f *native.Frame, function string, lent *native.Handle) (string, bool, error) {
	if _, err := f.Call(function, f.Handle(lent), f.OutBuffer()); err != nil {
		return "", false, err
	}
	return f.TakeOptional()
}

// read is the request said, its secrets those secrets.
func (e *Export) read(said request, secrets []secret.Secret) error {
	e.method = said.Method
	url, err := segment(said.URL, secrets)
	if err != nil {
		return err
	}
	if lent, ok := url.Secret(); ok {
		e.url = lent
	} else {
		plain, _ := url.Plain()
		e.url = secret.New(plain)
	}
	for _, header := range said.Headers {
		var name string
		if err := native.Unmarshal(header[0], &name); err != nil {
			return err
		}
		value, err := segment(header[1], secrets)
		if err != nil {
			return err
		}
		e.headers = append(e.headers, ExportHeader{Name: name, Value: secret.TextOf(value)})
	}
	if said.Most != nil {
		e.most, e.limited = *said.Most, true
	}
	return nil
}

// segment is the value the engine wrote as written: a text, or the secret at
// the place it names.
func segment(written json.RawMessage, secrets []secret.Secret) (secret.Segment, error) {
	if bytes.HasPrefix(bytes.TrimSpace(written), []byte(`"`)) {
		var plain string
		err := native.Unmarshal(written, &plain)
		return secret.Plain(plain), err
	}
	var pieces []struct {
		Secret int `json:"secret"`
	}
	if err := native.Unmarshal(written, &pieces); err != nil {
		return secret.Segment{}, err
	}
	if len(pieces) != 1 || pieces[0].Secret < 0 || pieces[0].Secret >= len(secrets) {
		return secret.Segment{}, native.Fault("the engine named a secret it did not hand over")
	}
	return secret.Of(secrets[pieces[0].Secret]), nil
}

// Signal is what it sends.
func (e *Export) Signal() Signal { return e.signal }

// Records is how many records it sends: spans, data points or log records.
func (e *Export) Records() int { return e.records }

// Host is the host it is sent to.
func (e *Export) Host() string { return e.host }

// Method is the request's method.
func (e *Export) Method() string { return e.method }

// URL is the whole address the request is sent to.
func (e *Export) URL() secret.Secret { return e.url }

// Headers is each header the request carries, in order.
func (e *Export) Headers() []ExportHeader { return append([]ExportHeader{}, e.headers...) }

// Body is what the request sends.
func (e *Export) Body() []byte { return append([]byte{}, e.body...) }

// Most is the most bytes of the collector's answer that are read, and
// false where there is no such limit.
func (e *Export) Most() (int, bool) { return e.most, e.limited }

// String names the export by what and how many it sends, and its host.
func (e *Export) String() string {
	if e == nil {
		return "Export(<nil>)"
	}
	return "Export(" + strconv.Itoa(e.records) + " " + string(e.signal) + " to " + e.host + ")"
}

// GoString is as String.
func (e *Export) GoString() string { return e.String() }

// Format writes String, whatever the verb.
func (e *Export) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, e.String()) }

// MarshalJSON writes String.
func (e *Export) MarshalJSON() ([]byte, error) { return json.Marshal(e.String()) }

// LogValue is String.
func (e *Export) LogValue() slog.Value { return slog.StringValue(e.String()) }

// GobEncode refuses: the export holds secrets.
func (e *Export) GobEncode() ([]byte, error) { return nil, errEncoded }

// Sent is what a collector answered a request with.
type Sent struct {
	Status  int
	Headers []Header
	Body    []byte
}

// Unanswered is the way a request went unanswered.
type Unanswered string

// The ways a request goes unanswered.
const (
	Unsendable  Unanswered = "unsendable"
	Refused     Unanswered = "refused"
	Unconnected Unanswered = "unconnected"
	Broken      Unanswered = "broken"
	TimedOut    Unanswered = "timed_out"
)

// UnansweredError is what a [Send] answers where the collector did not
// answer, by the way it went unanswered.
type UnansweredError struct {
	Why Unanswered
}

// Kind is the way it went unanswered.
func (e *UnansweredError) Kind() string { return string(e.Why) }

// Error says the collector did not answer, and how.
func (e *UnansweredError) Error() string {
	return "the collector did not answer (" + string(e.Why) + ")"
}

// Send is a client: it sends an export's request in ctx, the context of
// the call that flushes, and answers what the collector answered, or an
// [*UnansweredError] where it did not answer.
type Send func(ctx context.Context, export *Export) (Sent, error)

// answer is what a sender answered, as the engine reads it, and its body.
// An error that is no [*UnansweredError] is a request that broke.
func answer(sent Sent, err error) (map[string]any, []byte) {
	if err != nil {
		why := Broken
		var unanswered *UnansweredError
		if errors.As(err, &unanswered) {
			why = unanswered.Why
		}
		return map[string]any{"unanswered": string(why)}, nil
	}
	return map[string]any{"status": sent.Status, "headers": writtenHeaders(sent.Headers)}, sent.Body
}

// settle counts, by the engine's function named, what a sender answered
// of export, and gives how many records the collector took.
func settle(ctx context.Context, function string, handle *native.Handle, export *Export, sent Sent, err error) (int, error) {
	written, body := answer(sent, err)
	records := uint32(0)
	if export != nil {
		records = uint32(export.records)
	}
	taken, failed := native.Run(ctx, component, func(f *native.Frame) (uint32, error) {
		if _, err := f.Call(function, f.Handle(handle), f.U32(records), f.JSON(written), f.Bytes(body), f.OutSize()); err != nil {
			return 0, err
		}
		return f.ReadSize()
	})
	if failed != nil {
		return 0, raised(failed)
	}
	return int(taken), nil
}

// flush takes what take takes and sends it through send in ctx, at most
// rounds times, settling each answer, and gives how many records the
// collector took. An error of send that is no [*UnansweredError] is
// answered as it is, the records it was sending counted as failed. An
// answer is settled whether or not ctx was given up while it was sent, so
// what was taken is counted either way.
func flush(
	ctx context.Context, rounds int, take func(context.Context) (*Export, error),
	settled func(context.Context, *Export, Sent, error) (int, error), send Send,
) (int, error) {
	total := 0
	settling := context.WithoutCancel(ctx)
	for range rounds {
		export, err := take(ctx)
		if err != nil || export == nil {
			return total, err
		}
		sent, err := send(ctx, export)
		var unanswered *UnansweredError
		if err != nil && !errors.As(err, &unanswered) {
			_, _ = settled(settling, export, Sent{}, err)
			return total, err
		}
		taken, err := settled(settling, export, sent, err)
		total += taken
		if err != nil {
			return total, err
		}
	}
	return total, nil
}
