package trace

import (
	"context"
	"math"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/redact"
)

// Meter counts and measures a service's work, each set of attributes
// through the redactor. It may be used from several goroutines at once.
type Meter struct {
	handle      *native.Handle
	clock       func() time.Time
	temporality Temporality
}

// NewMeter is the meter of service, its points counting by temporality,
// started now, each text through redactor. Restarting and Random of
// options are a tracer's, and it refuses the first with an error of kind
// request.
func NewMeter(ctx context.Context, service string, redactor *redact.Redactor, temporality Temporality, options Options) (*Meter, error) {
	described := options.described(service)
	described["temporality"] = string(temporality)
	clock := options.clock()
	now := millis(clock())
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		if _, err := f.Call("lunarlight_trace_meter_new", f.JSON(described), f.Handle(native.Redactor(redactor)), f.F64(now), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_trace_meter_free")
	})
	if err != nil {
		return nil, raised(err)
	}
	return &Meter{handle: handle, clock: clock, temporality: temporality}, nil
}

// Close frees the meter now, rather than when it is no longer reached.
func (m *Meter) Close() { m.handle.Close() }

// Temporality is what its points count.
func (m *Meter) Temporality() Temporality { return m.temporality }

// Counter is the counter name: one that only ever grows. Asked for again
// by the same name, the meter hands out the same one.
func (m *Meter) Counter(ctx context.Context, name, description, unit string) (*Counter, error) {
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		if _, err := f.Call("lunarlight_trace_meter_counter", f.Handle(m.handle), f.Text(name), f.Text(description), f.Text(unit), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_trace_counter_free")
	})
	if err != nil {
		return nil, raised(err)
	}
	return &Counter{handle: handle, name: name}, nil
}

// Histogram is the histogram name, its buckets bounded by bounds: those
// that are numbers and finite, in rising order, each once; [DefaultBounds]
// where bounds is nil. Asked for again by the same name, the meter hands
// out the same one, with the bounds it was first given.
func (m *Meter) Histogram(ctx context.Context, name, description, unit string, bounds []float64) (*Histogram, error) {
	var written any
	if bounds != nil {
		finite := make([]float64, 0, len(bounds))
		for _, bound := range bounds {
			if !math.IsNaN(bound) && !math.IsInf(bound, 0) {
				finite = append(finite, bound)
			}
		}
		written = finite
	}
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		if _, err := f.Call("lunarlight_trace_meter_histogram", f.Handle(m.handle), f.Text(name), f.Text(description), f.Text(unit), f.JSON(written), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_trace_histogram_free")
	})
	if err != nil {
		return nil, raised(err)
	}
	return &Histogram{handle: handle, name: name}, nil
}

// Take is every metric as it stands now, written as the request that sends
// it to endpoint: nil where there is no point to send.
func (m *Meter) Take(ctx context.Context, endpoint *Endpoint) (*Export, error) {
	now := millis(m.clock())
	return taken(ctx, "lunarlight_trace_meter_take", m.handle, func(f *native.Frame) []native.Arg {
		return []native.Arg{f.Handle(endpoint.held()), f.F64(now)}
	})
}

// Settle counts what the collector answered of export, as a [Send]
// answers it, and gives how many points it took. It refuses with an
// [*ExportError] what the collector did not take.
func (m *Meter) Settle(ctx context.Context, export *Export, sent Sent, err error) (int, error) {
	return settle(ctx, "lunarlight_trace_meter_settle", m.handle, export, sent, err)
}

// Flush takes every metric and sends it to endpoint through send in ctx,
// and gives how many points the collector took.
func (m *Meter) Flush(ctx context.Context, endpoint *Endpoint, send Send) (int, error) {
	take := func(ctx context.Context) (*Export, error) { return m.Take(ctx, endpoint) }
	return flush(ctx, 1, take, m.Settle, send)
}

// Counts is what came of every point so far.
func (m *Meter) Counts(ctx context.Context) (Counts, error) {
	return counted(ctx, "lunarlight_trace_meter_counts", m.handle)
}

// Prometheus is every metric as Prometheus' text, counted from when the
// meter started.
func (m *Meter) Prometheus(ctx context.Context) (string, error) {
	now := millis(m.clock())
	written, err := native.Run(ctx, component, func(f *native.Frame) (string, error) {
		if _, err := f.Call("lunarlight_trace_meter_prometheus", f.Handle(m.handle), f.F64(now), f.OutBuffer()); err != nil {
			return "", err
		}
		return f.TakeText()
	})
	return written, raised(err)
}

// String names the meter by its temporality.
func (m *Meter) String() string { return "Meter(" + string(m.temporality) + ")" }

// Counter is a sum that only ever grows, told by its attributes. It shows
// its name.
type Counter struct {
	handle *native.Handle
	name   string
}

// Close frees the counter now; the meter keeps what it counted.
func (c *Counter) Close() { c.handle.Close() }

// Name is its name.
func (c *Counter) Name() string { return c.name }

// Add adds value to the sum of the set attributes, each through the
// redactor.
func (c *Counter) Add(ctx context.Context, value uint64, attributes ...Attribute) error {
	written := writtenAttributes(attributes)
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		_, err := f.Call("lunarlight_trace_counter_add", f.Handle(c.handle), native.Arg{value}, f.JSON(written))
		return struct{}{}, err
	})
	return raised(err)
}

// String names the counter.
func (c *Counter) String() string { return "Counter(" + c.name + ")" }

// Histogram is what is measured of each piece of work, in buckets, told by
// its attributes. It shows its name.
type Histogram struct {
	handle *native.Handle
	name   string
}

// Close frees the histogram now; the meter keeps what it measured.
func (h *Histogram) Close() { h.handle.Close() }

// Name is its name.
func (h *Histogram) Name() string { return h.name }

// Record counts value in the buckets of the set attributes, each through
// the redactor. A value that is no number, or is infinite, is passed over.
func (h *Histogram) Record(ctx context.Context, value float64, attributes ...Attribute) error {
	written := writtenAttributes(attributes)
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		_, err := f.Call("lunarlight_trace_histogram_record", f.Handle(h.handle), f.F64(value), f.JSON(written))
		return struct{}{}, err
	})
	return raised(err)
}

// String names the histogram.
func (h *Histogram) String() string { return "Histogram(" + h.name + ")" }
