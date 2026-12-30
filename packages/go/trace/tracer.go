package trace

import (
	"context"
	"crypto/rand"
	"fmt"
	"io"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/redact"
)

// Limits is how much is kept: how many records are held, how many go in
// one export, how many attributes each keeps, how long a text is kept, in
// bytes, how long a record waits before it is due to be sent, how many sets
// of attributes a metric keeps, and how many bytes the records held take
// together. A field left zero is the default, which [DefaultLimits] gives.
type Limits struct {
	Records    int
	Batch      int
	Attributes int
	Value      int
	Wait       time.Duration
	Series     int
	Bytes      int
}

// DefaultLimits is the limits where none are given.
func DefaultLimits() Limits {
	return Limits{Records: 2048, Batch: 512, Attributes: 128, Value: 4096, Wait: 5 * time.Second, Series: 2000, Bytes: 8 << 20}
}

// written is the limits as the engine reads them, each left zero left out,
// and nil where every one is.
func (l Limits) written() map[string]any {
	written := map[string]any{}
	for name, value := range map[string]int{
		"records": l.Records, "batch": l.Batch, "attributes": l.Attributes, "value": l.Value, "series": l.Series,
		"bytes": l.Bytes,
	} {
		if value != 0 {
			written[name] = value
		}
	}
	if l.Wait != 0 {
		written["wait_ms"] = l.Wait.Milliseconds()
	}
	if len(written) == 0 {
		return nil
	}
	return written
}

// batch is how many records go in one export.
func (l Limits) batch() int {
	if l.Batch > 0 {
		return l.Batch
	}
	return DefaultLimits().Batch
}

// Scope is the library that writes what is kept, and its version: none
// where the version is empty. A scope with no name is [DefaultScope].
type Scope struct {
	Name    string
	Version string
}

// Options is what a [Tracer], a [Meter] and a [Logger] are made with, each
// left out its default: the Resource's attributes beside the service's
// name, the Limits, the Scope, whether a tracer begins a trace of its own
// for every request, Restarting, which is a tracer's alone, the Clock the
// time is read from, the host's where it is nil, and the source of Random
// bytes a span's ids are drawn from, the host's where it is nil.
type Options struct {
	Resource   []Attribute
	Limits     Limits
	Scope      Scope
	Restarting bool
	Clock      func() time.Time
	Random     io.Reader
}

// described is what the engine is told of service before it starts.
func (o Options) described(service string) map[string]any {
	described := map[string]any{"service": service, "resource": writtenAttributes(o.Resource)}
	if limits := o.Limits.written(); limits != nil {
		described["limits"] = limits
	}
	if o.Scope.Name != "" {
		scope := map[string]any{"name": o.Scope.Name, "version": nil}
		if o.Scope.Version != "" {
			scope["version"] = o.Scope.Version
		}
		described["scope"] = scope
	}
	if o.Restarting {
		described["restarting"] = true
	}
	return described
}

// clock is the clock the options name, the host's where they name none.
func (o Options) clock() func() time.Time {
	if o.Clock == nil {
		return time.Now
	}
	return o.Clock
}

// millis is moment as the engine is told the time: the milliseconds since
// the Unix epoch, to the microsecond.
func millis(moment time.Time) float64 {
	return float64(moment.UnixMicro()) / 1000
}

// Counts is what came of what was kept so far: ended and kept, dropped as
// the queue was full, not begun as there were no random bytes, taken by
// the collector, rejected by it, and failed.
type Counts struct {
	Ended    int `json:"ended"`
	Dropped  int `json:"dropped"`
	Undrawn  int `json:"undrawn"`
	Sent     int `json:"sent"`
	Rejected int `json:"rejected"`
	Failed   int `json:"failed"`
}

// counted is what the engine's function named answers of what handle
// counted.
func counted(ctx context.Context, function string, handle *native.Handle) (Counts, error) {
	return native.Run(ctx, component, func(f *native.Frame) (Counts, error) {
		var counts Counts
		if _, err := f.Call(function, f.Handle(handle), f.OutBuffer()); err != nil {
			return counts, err
		}
		return counts, f.TakeJSON(&counts)
	})
}

// pending is how many records handle holds, as the engine's function
// named answers.
func pending(ctx context.Context, function string, handle *native.Handle) (int, error) {
	return native.Run(ctx, component, func(f *native.Frame) (int, error) {
		if _, err := f.Call(function, f.Handle(handle), f.OutSize()); err != nil {
			return 0, err
		}
		held, err := f.ReadSize()
		return int(held), err
	})
}

// due is whether what handle holds is due to be sent at now, as the
// engine's function named answers.
func due(ctx context.Context, function string, handle *native.Handle, now time.Time) (bool, error) {
	return native.Run(ctx, component, func(f *native.Frame) (bool, error) {
		if _, err := f.Call(function, f.Handle(handle), f.F64(millis(now)), f.OutBool()); err != nil {
			return false, err
		}
		return f.ReadBool()
	})
}

// taken is the export the engine's function named takes of handle, lent
// args before where it is written: nil where there is nothing to send.
func taken(ctx context.Context, function string, handle *native.Handle, args func(f *native.Frame) []native.Arg) (*Export, error) {
	handed, err := native.Run(ctx, component, func(f *native.Frame) (*handedOver, error) {
		lent := append([]native.Arg{f.Handle(handle)}, args(f)...)
		if _, err := f.Call(function, append(lent, f.OutHandle())...); err != nil {
			return nil, err
		}
		held, err := f.TakeHandle("lunarlight_trace_export_free")
		if err != nil || held == nil {
			return nil, err
		}
		return exported(f, held)
	})
	if err != nil {
		return nil, raised(err)
	}
	if handed == nil {
		return nil, nil
	}
	return handed.made(ctx)
}

// nothing lends no arguments.
func nothing(*native.Frame) []native.Arg { return nil }

// Status is how a span's work went: unset, ok, or an error with its words,
// which pass through the redactor. It shows its code alone.
type Status struct {
	code  string
	words string
}

// The statuses that say no words.
var (
	// StatusUnset says nothing of how the work went.
	StatusUnset = Status{code: "unset"}
	// StatusOK says the work went well.
	StatusOK = Status{code: "ok"}
)

// ErrorStatus says the work failed, for the reason words give.
func ErrorStatus(words string) Status { return Status{code: "error", words: words} }

// Code is unset, ok or error.
func (s Status) Code() string {
	if s.code == "" {
		return "unset"
	}
	return s.code
}

// String is its code.
func (s Status) String() string { return s.Code() }

// GoString is its code.
func (s Status) GoString() string { return "Status(" + s.Code() + ")" }

// Format writes its code, whatever the verb: its words may say what the
// redactor takes out.
func (s Status) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, s.Code()) }

// written is the status as the engine reads one.
func (s Status) written() any {
	if s.code == "error" {
		return map[string]any{"error": s.words}
	}
	return s.Code()
}

// Tracer begins spans and keeps them until they are sent to the
// collector. It sends nothing on its own: [Tracer.Flush] sends what is
// held through a sender. It may be used from several goroutines at once.
type Tracer struct {
	handle *native.Handle
	clock  func() time.Time
	random io.Reader
	batch  int
}

// NewTracer is the tracer of service, sending its spans to endpoint, each
// text through redactor. It refuses, with an error of kind request, a
// closed endpoint or redactor, or limits the engine cannot keep.
func NewTracer(ctx context.Context, service string, endpoint *Endpoint, redactor *redact.Redactor, options Options) (*Tracer, error) {
	described := options.described(service)
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		lent := f.Handle(native.Redactor(redactor))
		if _, err := f.Call("lunarlight_trace_tracer_new", f.JSON(described), f.Handle(endpoint.held()), lent, f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_trace_tracer_free")
	})
	if err != nil {
		return nil, raised(err)
	}
	random := options.Random
	if random == nil {
		random = rand.Reader
	}
	return &Tracer{handle: handle, clock: options.clock(), random: random, batch: options.Limits.batch()}, nil
}

// Close frees the tracer now, rather than when it is no longer reached.
func (t *Tracer) Close() { t.handle.Close() }

// Begin is a span named name, of kind, begun now: a child of parent, or
// the first span of a trace of its own where parent is nil. Its ids are
// drawn from 24 bytes read whole from the tracer's random source, however
// many reads that takes. It is nil where the source fails before it gives
// them, which is counted.
func (t *Tracer) Begin(ctx context.Context, name string, kind Kind, parent *SpanContext) (*Span, error) {
	begun := map[string]any{"name": name, "kind": string(kind), "parent": nil}
	if parent != nil {
		begun["parent"] = parent.handed()
	}
	drawn := make([]byte, mostDrawn)
	if _, err := io.ReadFull(t.random, drawn); err != nil {
		drawn = nil
	}
	now := millis(t.clock())
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		if _, err := f.Call("lunarlight_trace_tracer_begin", f.Handle(t.handle), f.JSON(begun), f.Bytes(drawn), f.F64(now), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_trace_span_free")
	})
	if err != nil {
		return nil, raised(err)
	}
	if handle == nil {
		return nil, nil
	}
	return &Span{handle: handle, clock: t.clock}, nil
}

// CarriedOn is the context of the trace a request carries on, its headers
// in the order they came: nil where it carries none, or the tracer begins
// a trace of its own for every request.
func (t *Tracer) CarriedOn(ctx context.Context, headers []Header) (*SpanContext, error) {
	written := writtenHeaders(headers)
	read, err := native.Run(ctx, component, func(f *native.Frame) (*shown, error) {
		var read *shown
		if _, err := f.Call("lunarlight_trace_tracer_carried_on", f.Handle(t.handle), f.JSON(written), f.OutBuffer()); err != nil {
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

// Counts is what came of every span so far.
func (t *Tracer) Counts(ctx context.Context) (Counts, error) {
	return counted(ctx, "lunarlight_trace_tracer_counts", t.handle)
}

// Pending is how many spans have ended and are held, not sent yet.
func (t *Tracer) Pending(ctx context.Context) (int, error) {
	return pending(ctx, "lunarlight_trace_tracer_pending", t.handle)
}

// Due is whether what is held is due to be sent: a whole batch, half
// of the bytes that may be held, or a span that has waited as long as the
// limits let it.
func (t *Tracer) Due(ctx context.Context) (bool, error) {
	return due(ctx, "lunarlight_trace_tracer_due", t.handle, t.clock())
}

// Take is the oldest spans held, a batch of them, written as the request
// that sends them: nil where none is held.
func (t *Tracer) Take(ctx context.Context) (*Export, error) {
	return taken(ctx, "lunarlight_trace_tracer_take", t.handle, nothing)
}

// Settle counts what the collector answered of export, as a [Send]
// answers it, and gives how many spans it took. It refuses with an
// [*ExportError] what the collector did not take.
func (t *Tracer) Settle(ctx context.Context, export *Export, sent Sent, err error) (int, error) {
	return settle(ctx, "lunarlight_trace_tracer_settle", t.handle, export, sent, err)
}

// Flush sends what is held through send in ctx, a batch at a time, until
// what was held as it was called is sent, and gives how many spans the collector
// took. It stops at the first batch that failed, and leaves what is held
// after it for the next call.
func (t *Tracer) Flush(ctx context.Context, send Send) (int, error) {
	held, err := t.Pending(ctx)
	if err != nil {
		return 0, err
	}
	return flush(ctx, (held+t.batch-1)/t.batch, t.Take, t.Settle, send)
}

// String names the tracer, which shows nothing it was told.
func (t *Tracer) String() string { return "Tracer" }

// Span is one piece of work a tracer began. What it is told is kept once
// it ends; nothing is told it after.
type Span struct {
	handle *native.Handle
	clock  func() time.Time
}

// Close frees the span now, rather than when it is no longer reached.
// A span that has not ended is not kept.
func (s *Span) Close() { s.handle.Close() }

// Context is where it stands in its trace.
func (s *Span) Context(ctx context.Context) (SpanContext, error) {
	read, err := native.Run(ctx, component, func(f *native.Frame) (shown, error) {
		var read shown
		if _, err := f.Call("lunarlight_trace_span_context", f.Handle(s.handle), f.OutBuffer()); err != nil {
			return read, err
		}
		return read, f.TakeJSON(&read)
	})
	if err != nil {
		return SpanContext{}, raised(err)
	}
	return read.context(), nil
}

// Recording is whether what it is told is kept: it has not ended, and its
// trace is sampled.
func (s *Span) Recording(ctx context.Context) (bool, error) {
	return native.Run(ctx, component, func(f *native.Frame) (bool, error) {
		if _, err := f.Call("lunarlight_trace_span_recording", f.Handle(s.handle), f.OutBool()); err != nil {
			return false, err
		}
		return f.ReadBool()
	})
}

// Rename names it name, in place of the name it was begun with.
func (s *Span) Rename(ctx context.Context, name string) error {
	return s.told(ctx, "lunarlight_trace_span_name", func(f *native.Frame) native.Arg { return f.Text(name) })
}

// Set says each of attributes of it, through the redactor.
func (s *Span) Set(ctx context.Context, attributes ...Attribute) error {
	written := writtenAttributes(attributes)
	return s.told(ctx, "lunarlight_trace_span_set", func(f *native.Frame) native.Arg { return f.JSON(written) })
}

// SetStatus says how it went.
func (s *Span) SetStatus(ctx context.Context, status Status) error {
	written := status.written()
	return s.told(ctx, "lunarlight_trace_span_status", func(f *native.Frame) native.Arg { return f.JSON(written) })
}

// End ends it now, keeping it to be sent where its trace is sampled. It is
// ended once: what it is told after is not kept.
func (s *Span) End(ctx context.Context) error {
	now := millis(s.clock())
	return s.told(ctx, "lunarlight_trace_span_end", func(f *native.Frame) native.Arg { return f.F64(now) })
}

// told tells the span, by the engine's function named, what lent lends.
func (s *Span) told(ctx context.Context, function string, lent func(f *native.Frame) native.Arg) error {
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		_, err := f.Call(function, f.Handle(s.handle), lent(f))
		return struct{}{}, err
	})
	return raised(err)
}

// String names the span, which shows nothing it was told.
func (s *Span) String() string { return "Span" }
