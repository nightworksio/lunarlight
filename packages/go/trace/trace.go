package trace

import (
	"context"
	"encoding/json"
	"errors"
	"math"
	"slices"
	"strings"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// component is the name the engine carries this package's engine by.
const component = "trace"

// The headers a trace is carried on in, and what is kept of each.
const (
	// TraceparentHeader is the header a trace is carried on in.
	TraceparentHeader = "traceparent"

	// TracestateHeader is the header that carries what the services of a
	// trace keep of their own.
	TracestateHeader = "tracestate"

	// MostMembers is the most members a tracestate holds.
	MostMembers = 32

	// MostAnswer is the most bytes of a collector's answer that are read.
	MostAnswer = 64 << 10

	// Overflow is the attribute a point is counted under once a metric
	// holds as many sets of attributes as its limits allow.
	Overflow = "otel.metric.overflow"

	// ServiceAttribute is the attribute of the resource that names the
	// service.
	ServiceAttribute = "service.name"

	// DefaultScope is the scope everything is written under, unless
	// another is given.
	DefaultScope = "lunarlight-trace"
)

// mostDrawn is the most random bytes a span's ids take: a trace's id of
// sixteen and its own of eight.
const mostDrawn = 24

// DefaultBounds is the bounds of a histogram's buckets where none are
// given, as OpenTelemetry has them.
func DefaultBounds() []float64 {
	return []float64{0, 5, 10, 25, 50, 75, 100, 250, 500, 750, 1000, 2500, 5000, 7500, 10000}
}

// SecondsBounds is the bounds OpenTelemetry's semantic conventions give a
// duration in seconds.
func SecondsBounds() []float64 {
	return []float64{0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1, 2.5, 5, 7.5, 10}
}

// Kind is what a span is to the work around it.
type Kind string

// Every kind of span, in the order OTLP numbers them.
const (
	Internal Kind = "internal"
	Server   Kind = "server"
	Client   Kind = "client"
	Producer Kind = "producer"
	Consumer Kind = "consumer"
)

// Severity is how much a log record matters.
type Severity string

// Every severity, from the least.
const (
	SeverityTrace Severity = "trace"
	SeverityDebug Severity = "debug"
	SeverityInfo  Severity = "info"
	SeverityWarn  Severity = "warn"
	SeverityError Severity = "error"
	SeverityFatal Severity = "fatal"
)

// Temporality is what a metric's points count: what came since it was last
// read, or everything since the meter started.
type Temporality string

// Every temporality, in the order OTLP numbers them.
const (
	Delta      Temporality = "delta"
	Cumulative Temporality = "cumulative"
)

// Encoding is how what is sent is written.
type Encoding string

// Every encoding.
const (
	JSON     Encoding = "json"
	Protobuf Encoding = "protobuf"
	GRPC     Encoding = "grpc"
)

// Signal is what a service says of its work, each sent apart.
type Signal string

// Every signal, in the order OTLP numbers them.
const (
	Traces  Signal = "traces"
	Metrics Signal = "metrics"
	Logs    Signal = "logs"
)

// Header is a header of a request, its name and its value.
type Header struct {
	Name  string
	Value string
}

// writtenHeaders is headers as the engine reads them: each a name and
// its value.
func writtenHeaders(headers []Header) [][2]string {
	written := make([][2]string, 0, len(headers))
	for _, header := range headers {
		written = append(written, [2]string{header.Name, header.Value})
	}
	return written
}

// Attribute is what is said of a span, a metric's point or a record under
// a key: a text, a whole number of 64 bits, a flag or a double, or a list of
// one of these. Two attributes of lists are not compared with ==, as Go
// compares no slices.
type Attribute struct {
	key   string
	value any
}

// Text is the attribute key of the text value.
func Text(key, value string) Attribute { return Attribute{key: key, value: value} }

// Int is the attribute key of the whole number value.
func Int(key string, value int64) Attribute { return Attribute{key: key, value: value} }

// Bool is the attribute key of the flag value.
func Bool(key string, value bool) Attribute { return Attribute{key: key, value: value} }

// Double is the attribute key of the double value, which may be no number
// or infinite.
func Double(key string, value float64) Attribute { return Attribute{key: key, value: value} }

// Texts is the attribute key of the list of texts values.
func Texts(key string, values ...string) Attribute {
	return Attribute{key: key, value: append([]string{}, values...)}
}

// Ints is the attribute key of the list of whole numbers values.
func Ints(key string, values ...int64) Attribute {
	return Attribute{key: key, value: append([]int64{}, values...)}
}

// Bools is the attribute key of the list of flags values.
func Bools(key string, values ...bool) Attribute {
	return Attribute{key: key, value: append([]bool{}, values...)}
}

// Doubles is the attribute key of the list of doubles values, each of which
// may be no number or infinite.
func Doubles(key string, values ...float64) Attribute {
	return Attribute{key: key, value: append([]float64{}, values...)}
}

// Key is what it is said under.
func (a Attribute) Key() string { return a.key }

// Value is what it says: a string, an int64, a bool or a float64, or a slice
// of one of them, a copy of the attribute's own.
func (a Attribute) Value() any {
	switch value := a.value.(type) {
	case []string:
		return slices.Clone(value)
	case []int64:
		return slices.Clone(value)
	case []bool:
		return slices.Clone(value)
	case []float64:
		return slices.Clone(value)
	default:
		return value
	}
}

// written is the attribute as the engine reads one.
func (a Attribute) written() map[string]any {
	switch value := a.value.(type) {
	case string:
		return map[string]any{"key": a.key, "text": value}
	case int64:
		return map[string]any{"key": a.key, "int": value}
	case bool:
		return map[string]any{"key": a.key, "bool": value}
	case float64:
		return map[string]any{"key": a.key, "double": writtenDouble(value)}
	case []string:
		return map[string]any{"key": a.key, "texts": value}
	case []int64:
		return map[string]any{"key": a.key, "ints": value}
	case []bool:
		return map[string]any{"key": a.key, "bools": value}
	case []float64:
		doubles := make([]any, 0, len(value))
		for _, double := range value {
			doubles = append(doubles, writtenDouble(double))
		}
		return map[string]any{"key": a.key, "doubles": doubles}
	default:
		// The zero Attribute: an empty text, which says nothing.
		return map[string]any{"key": a.key, "text": ""}
	}
}

// writtenDouble is value as the engine reads one: a number, or the name of
// one JSON has no number for.
func writtenDouble(value float64) any {
	switch {
	case math.IsNaN(value):
		return "NaN"
	case math.IsInf(value, 1):
		return "Infinity"
	case math.IsInf(value, -1):
		return "-Infinity"
	default:
		return value
	}
}

// writtenAttributes is attributes as the engine reads them.
func writtenAttributes(attributes []Attribute) []map[string]any {
	written := make([]map[string]any, 0, len(attributes))
	for _, attribute := range attributes {
		written = append(written, attribute.written())
	}
	return written
}

// TraceparentError is a traceparent that cannot be read, by its kind:
// malformed, forbidden_version, trailing, zero_trace_id or zero_parent_id.
type TraceparentError struct {
	said *lunarlight.Error
}

// Kind is why, by the name every language shares.
func (e *TraceparentError) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *TraceparentError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *TraceparentError) Unwrap() error { return e.said }

// TraceStateError is a tracestate that cannot be read, by its kind:
// member, key, value, repeated or too_many.
type TraceStateError struct {
	said *lunarlight.Error
}

// Kind is why, by the name every language shares.
func (e *TraceStateError) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *TraceStateError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *TraceStateError) Unwrap() error { return e.said }

// ExportError is records the collector did not take, which are counted as
// failed and not sent again, by its kind: unanswered, refused or failed.
// Its message never names the collector's address.
type ExportError struct {
	said     *lunarlight.Error
	records  int
	mayPass  bool
	status   int
	answered bool
}

// Kind is why, by the name every language shares.
func (e *ExportError) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *ExportError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *ExportError) Unwrap() error { return e.said }

// Records is how many records were lost.
func (e *ExportError) Records() int { return e.records }

// MayPass is whether the next request may fare better.
func (e *ExportError) MayPass() bool { return e.mayPass }

// Status is the status the collector answered with, and false where it
// did not answer.
func (e *ExportError) Status() (int, bool) { return e.status, e.answered }

// raised is a failure of the engine's as the error of this package's that
// it is, where it is one.
func raised(err error) error {
	var said *lunarlight.Error
	if !errors.As(err, &said) {
		return err
	}
	switch said.Kind() {
	case "malformed", "forbidden_version", "trailing", "zero_trace_id", "zero_parent_id":
		return &TraceparentError{said: said}
	case "member", "key", "value", "repeated", "too_many":
		return &TraceStateError{said: said}
	}
	detail := said.Detail()
	records, counted := whole(detail["records"])
	if !counted {
		return err
	}
	refused := &ExportError{said: said, records: records}
	mayPass, ok := detail["may_pass"].(bool)
	if !ok {
		return native.Fault("the engine refused an export, and not whether the next may pass")
	}
	refused.mayPass = mayPass
	refused.status, refused.answered = whole(detail["status"])
	return refused
}

// whole is the whole number the engine wrote as value, and whether it
// wrote one.
func whole(value any) (int, bool) {
	number, ok := value.(json.Number)
	if !ok {
		return 0, false
	}
	read, err := number.Int64()
	return int(read), err == nil
}

// TraceState is what the services of a trace keep of their own, each under
// a key of its own, as a tracestate carries it. Its String is the header;
// its GoString shows its keys alone, as a value is another service's.
type TraceState struct {
	members [][2]string
}

// NewTraceState is the state of members, each a key and its value, in
// order.
func NewTraceState(members ...[2]string) TraceState {
	return TraceState{members: append([][2]string{}, members...)}
}

// ReadTraceState is the state the values of each tracestate header say,
// in order. It refuses with a [*TraceStateError] a member that cannot be
// read, a key given twice, or more than [MostMembers].
func ReadTraceState(ctx context.Context, values ...string) (TraceState, error) {
	listed := append([]string{}, values...)
	read, err := native.Run(ctx, component, func(f *native.Frame) (stateRead, error) {
		var read stateRead
		if _, err := f.Call("lunarlight_trace_tracestate", f.JSON(listed), f.OutBuffer()); err != nil {
			return read, err
		}
		return read, f.TakeJSON(&read)
	})
	if err != nil {
		return TraceState{}, raised(err)
	}
	return TraceState{members: read.Members}, nil
}

// stateRead is a tracestate as the engine reads one.
type stateRead struct {
	Members [][2]string `json:"members"`
}

// Members is each member, its key and its value, in order.
func (s TraceState) Members() [][2]string { return append([][2]string{}, s.members...) }

// String is the state as its header carries it.
func (s TraceState) String() string {
	written := make([]string, 0, len(s.members))
	for _, member := range s.members {
		written = append(written, member[0]+"="+member[1])
	}
	return strings.Join(written, ",")
}

// GoString names the state by its keys alone.
func (s TraceState) GoString() string {
	keys := make([]string, 0, len(s.members))
	for _, member := range s.members {
		keys = append(keys, member[0])
	}
	return "TraceState(" + strings.Join(keys, ",") + ")"
}

// SpanContext is where a span stands: the trace it is a part of, its own
// id, whether the trace is sampled, whether it is another service's, read
// from a request, and what the services of the trace keep of their own.
type SpanContext struct {
	TraceID string
	SpanID  string
	Sampled bool
	Remote  bool
	State   TraceState
}

// Traceparent is its traceparent, of version 00.
func (c SpanContext) Traceparent() string {
	flags := "00"
	if c.Sampled {
		flags = "01"
	}
	return "00-" + c.TraceID + "-" + c.SpanID + "-" + flags
}

// handed is the context as the engine reads one back.
func (c SpanContext) handed() map[string]any {
	return map[string]any{"traceparent": c.Traceparent(), "tracestate": c.State.String(), "remote": c.Remote}
}

// Carried is the headers a request carries it on to the service it is
// sent to in: its traceparent, and its tracestate where it holds a member.
func (c SpanContext) Carried(ctx context.Context) ([]Header, error) {
	handed := c.handed()
	written, err := native.Run(ctx, component, func(f *native.Frame) ([][2]string, error) {
		var written [][2]string
		if _, err := f.Call("lunarlight_trace_carried", f.JSON(handed), f.OutBuffer()); err != nil {
			return nil, err
		}
		return written, f.TakeJSON(&written)
	})
	if err != nil {
		return nil, raised(err)
	}
	headers := make([]Header, 0, len(written))
	for _, header := range written {
		headers = append(headers, Header{Name: header[0], Value: header[1]})
	}
	return headers, nil
}

// shown is a context as the engine writes one.
type shown struct {
	TraceID string      `json:"trace_id"`
	SpanID  string      `json:"span_id"`
	Sampled bool        `json:"sampled"`
	Remote  bool        `json:"remote"`
	Members [][2]string `json:"members"`
}

// context is the context the engine wrote as read.
func (read shown) context() SpanContext {
	return SpanContext{
		TraceID: read.TraceID, SpanID: read.SpanID, Sampled: read.Sampled,
		Remote: read.Remote, State: TraceState{members: read.Members},
	}
}

// ReadTraceparent is the context a traceparent says, another service's:
// the space and the tab around it are passed over. It refuses with a
// [*TraceparentError] one not of the form W3C Trace Context writes it in,
// of the version ff, of version 00 with more after its flags, or naming a
// trace or a parent that is all zero.
func ReadTraceparent(ctx context.Context, text string) (SpanContext, error) {
	type read struct {
		TraceID  string `json:"trace_id"`
		ParentID string `json:"parent_id"`
		Sampled  bool   `json:"sampled"`
	}
	said, err := native.Run(ctx, component, func(f *native.Frame) (read, error) {
		var said read
		if _, err := f.Call("lunarlight_trace_traceparent", f.Text(text), f.OutBuffer()); err != nil {
			return said, err
		}
		return said, f.TakeJSON(&said)
	})
	if err != nil {
		return SpanContext{}, raised(err)
	}
	return SpanContext{TraceID: said.TraceID, SpanID: said.ParentID, Sampled: said.Sampled, Remote: true}, nil
}

// Received is the context a request was sent with, its headers in the order
// they came: nil where it carries no traceparent, more than one, or one
// that cannot be read.
func Received(ctx context.Context, headers []Header) (*SpanContext, error) {
	written := writtenHeaders(headers)
	read, err := native.Run(ctx, component, func(f *native.Frame) (*shown, error) {
		var read *shown
		if _, err := f.Call("lunarlight_trace_received", f.JSON(written), f.OutBuffer()); err != nil {
			return nil, err
		}
		return read, f.TakeJSON(&read)
	})
	if err != nil || read == nil {
		return nil, raised(err)
	}
	carried := read.context()
	return &carried, nil
}
