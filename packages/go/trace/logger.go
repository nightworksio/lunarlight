package trace

import (
	"context"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/redact"
)

// Logger writes a service's log records and keeps them until they are
// sent to its collector. It sends nothing on its own: [Logger.Flush] sends
// what is held through a sender. It may be used from several goroutines at
// once.
type Logger struct {
	handle *native.Handle
	clock  func() time.Time
	batch  int
}

// NewLogger is the logger of service, sending its records to endpoint,
// each text through redactor. Restarting and Random of options are a
// tracer's, and it refuses the first with an error of kind request.
func NewLogger(ctx context.Context, service string, endpoint *Endpoint, redactor *redact.Redactor, options Options) (*Logger, error) {
	described := options.described(service)
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		lent := f.Handle(native.Redactor(redactor))
		if _, err := f.Call("lunarlight_trace_logger_new", f.JSON(described), f.Handle(endpoint.held()), lent, f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_trace_logger_free")
	})
	if err != nil {
		return nil, raised(err)
	}
	return &Logger{handle: handle, clock: options.clock(), batch: options.Limits.batch()}, nil
}

// Close frees the logger now, rather than when it is no longer reached.
func (l *Logger) Close() { l.handle.Close() }

// Emit writes body, of severity, saying attributes beside it, now, in the
// span within stands for where it is not nil: each text through the
// redactor.
func (l *Logger) Emit(ctx context.Context, severity Severity, body string, within *SpanContext, attributes ...Attribute) error {
	emitted := map[string]any{
		"severity": string(severity), "body": body, "attributes": writtenAttributes(attributes), "context": nil,
	}
	if within != nil {
		emitted["context"] = within.handed()
	}
	now := millis(l.clock())
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		_, err := f.Call("lunarlight_trace_logger_emit", f.Handle(l.handle), f.JSON(emitted), f.F64(now))
		return struct{}{}, err
	})
	return raised(err)
}

// Counts is what came of every record so far.
func (l *Logger) Counts(ctx context.Context) (Counts, error) {
	return counted(ctx, "lunarlight_trace_logger_counts", l.handle)
}

// Pending is how many records are held, not sent yet.
func (l *Logger) Pending(ctx context.Context) (int, error) {
	return pending(ctx, "lunarlight_trace_logger_pending", l.handle)
}

// Due is whether what is held is due to be sent.
func (l *Logger) Due(ctx context.Context) (bool, error) {
	return due(ctx, "lunarlight_trace_logger_due", l.handle, l.clock())
}

// Take is the oldest records held, a batch of them, written as the request
// that sends them: nil where none is held.
func (l *Logger) Take(ctx context.Context) (*Export, error) {
	return taken(ctx, "lunarlight_trace_logger_take", l.handle, nothing)
}

// Settle counts what the collector answered of export, as a [Send]
// answers it, and gives how many records it took. It refuses with an
// [*ExportError] what the collector did not take.
func (l *Logger) Settle(ctx context.Context, export *Export, sent Sent, err error) (int, error) {
	return settle(ctx, "lunarlight_trace_logger_settle", l.handle, export, sent, err)
}

// Flush sends what is held through send in ctx, a batch at a time, and
// gives how many records the collector took. It stops at the first batch that
// failed.
func (l *Logger) Flush(ctx context.Context, send Send) (int, error) {
	held, err := l.Pending(ctx)
	if err != nil {
		return 0, err
	}
	return flush(ctx, (held+l.batch-1)/l.batch, l.Take, l.Settle, send)
}

// String names the logger, which shows nothing it was told.
func (l *Logger) String() string { return "Logger" }
