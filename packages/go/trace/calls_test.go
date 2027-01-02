package trace_test

import (
	"context"
	"errors"
	"fmt"
	"slices"
	"strings"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/trace"
)

// What a tracer, a meter and a logger hold is counted, due, taken and sent,
// and once one is closed every call of it is refused.

// sending is an endpoint of the collector.
func sending(t *testing.T) *trace.Endpoint {
	t.Helper()
	made, err := trace.JSONEndpoint(t.Context(), secret.New(collector))
	if err != nil {
		t.Fatal(err)
	}
	return made
}

// took is a client whose collector takes what it is sent.
func took(context.Context, *trace.Export) (trace.Sent, error) {
	return trace.Sent{Status: 200}, nil
}

func TestAnEndpointIsShownByItsEncodingAndItsHost(t *testing.T) {
	made := sending(t)
	defer made.Close()
	const shown = "Endpoint(json, collector.example)"
	if made.Encoding() != trace.JSON || made.GoString() != shown || made.LogValue().String() != shown {
		t.Errorf("an endpoint of %s is shown to Go as %s, and logged as %s", made.Encoding(), made.GoString(), made.LogValue())
	}
	var none *trace.Endpoint
	if none.String() != "Endpoint(<nil>)" {
		t.Errorf("no endpoint is shown as %s", none.String())
	}
	none.Close()
}

// carriedOn is a span that tracer began within the trace a request carries on,
// and that has ended.
func carriedOn(t *testing.T, tracer *trace.Tracer) *trace.Span {
	t.Helper()
	carried, err := tracer.CarriedOn(t.Context(), []lunarlight.Header{{Name: "traceparent", Value: parent}})
	if err != nil || carried == nil || carried.Traceparent() != parent || !carried.Remote {
		t.Fatalf("the trace carried on is %+v: %v", carried, err)
	}
	if none, err := tracer.CarriedOn(t.Context(), nil); err != nil || none != nil {
		t.Errorf("a request that carries no trace carries %+v: %v", none, err)
	}
	span, err := tracer.Begin(t.Context(), "sweep", trace.Internal, carried)
	if err != nil || span == nil {
		t.Fatalf("no span was begun: %v", err)
	}
	if recording, err := span.Recording(t.Context()); err != nil || !recording || span.String() != "Span" {
		t.Errorf("%s begun is recording: %v, %v", span, recording, err)
	}
	if err := errors.Join(span.Rename(t.Context(), "tidy"), span.End(t.Context())); err != nil {
		t.Fatal(err)
	}
	if recording, err := span.Recording(t.Context()); err != nil || recording {
		t.Errorf("a span that ended is recording: %v", err)
	}
	return span
}

// refusedOnceClosed holds every call of tracer and of span, which are closed,
// to being refused.
func refusedOnceClosed(t *testing.T, tracer *trace.Tracer, span *trace.Span) {
	t.Helper()
	for name, call := range map[string]func() error{
		"a begin":       func() error { _, err := tracer.Begin(t.Context(), "a", trace.Internal, nil); return err },
		"a trace":       func() error { _, err := tracer.CarriedOn(t.Context(), nil); return err },
		"the count":     func() error { _, err := tracer.Counts(t.Context()); return err },
		"a take":        func() error { _, err := tracer.Take(t.Context()); return err },
		"a flush":       func() error { _, err := tracer.Flush(t.Context(), took); return err },
		"the context":   func() error { _, err := span.Context(t.Context()); return err },
		"the recording": func() error { _, err := span.Recording(t.Context()); return err },
		"the end":       func() error { return span.End(t.Context()) },
	} {
		if err := call(); !errors.Is(err, lunarlight.ErrRequest) {
			t.Errorf("%s of what is closed answers %v", name, err)
		}
	}
}

func TestWhatASpanWasToldIsSentOnceItIsDue(t *testing.T) {
	endpoint := sending(t)
	defer endpoint.Close()
	tracer, err := trace.NewTracer(t.Context(), "notes", endpoint, redactor(), trace.Options{Limits: trace.Limits{Batch: 1}})
	if err != nil {
		t.Fatal(err)
	}
	if tracer.String() != "Tracer" {
		t.Errorf("a tracer is shown as %s", tracer)
	}
	if due, err := tracer.Due(t.Context()); err != nil || due {
		t.Errorf("a tracer that holds nothing is due: %v", err)
	}
	span := carriedOn(t, tracer)
	if due, err := tracer.Due(t.Context()); err != nil || !due {
		t.Errorf("a whole batch is not due: %v", err)
	}
	away := errors.New("the client broke")
	export, err := tracer.Take(t.Context())
	if err != nil || export == nil {
		t.Fatalf("nothing was taken: %v", err)
	}
	const shown = "Export(1 traces to collector.example)"
	if export.GoString() != shown || export.LogValue().String() != shown || export.Method() != "POST" {
		t.Errorf("an export by %s is shown to Go as %s, and logged as %s", export.Method(), export.GoString(), export.LogValue())
	}
	var none *trace.Export
	if none.String() != "Export(<nil>)" {
		t.Errorf("no export is shown as %s", none.String())
	}
	var lost *trace.ExportError
	if taken, err := tracer.Settle(t.Context(), export, trace.Sent{}, away); !errors.As(err, &lost) || lost.Records() != 1 || taken != 0 {
		t.Errorf("a request that broke is settled as %d: %v", taken, err)
	}
	span.Close()
	tracer.Close()
	refusedOnceClosed(t, tracer, span)
}

func TestAClientThatBreaksGivesTheFlushUpAndLosesWhatItWasSending(t *testing.T) {
	tracer := ended(t)
	away := errors.New("the client broke")
	taken, err := tracer.Flush(t.Context(), func(context.Context, *trace.Export) (trace.Sent, error) { return trace.Sent{}, away })
	if err != away || taken != 0 {
		t.Errorf("a flush whose client breaks took %d: %v", taken, err)
	}
	if counts, err := tracer.Counts(t.Context()); err != nil || counts.Failed != 1 {
		t.Errorf("what the client was sending is counted as %+v: %v", counts, err)
	}
}

func TestALoggerSendsWhatItHolds(t *testing.T) {
	endpoint := sending(t)
	defer endpoint.Close()
	logger, err := trace.NewLogger(t.Context(), "notes", endpoint, redactor(), trace.Options{Limits: trace.Limits{Batch: 1}})
	if err != nil {
		t.Fatal(err)
	}
	if err := logger.Emit(t.Context(), trace.SeverityInfo, "tidied", nil); err != nil {
		t.Fatal(err)
	}
	if held, err := logger.Pending(t.Context()); err != nil || held != 1 || logger.String() != "Logger" {
		t.Errorf("%s holds %d records: %v", logger, held, err)
	}
	if due, err := logger.Due(t.Context()); err != nil || !due {
		t.Errorf("a whole batch is not due: %v", err)
	}
	if taken, err := logger.Flush(t.Context(), took); err != nil || taken != 1 {
		t.Errorf("the collector took %d records: %v", taken, err)
	}
	if counts, err := logger.Counts(t.Context()); err != nil || counts.Sent != 1 {
		t.Errorf("the record sent is counted as %+v: %v", counts, err)
	}
	logger.Close()
	if _, err := logger.Flush(t.Context(), took); !errors.Is(err, lunarlight.ErrRequest) {
		t.Errorf("a logger that is closed answers %v", err)
	}
}

func TestAMeterSendsWhatItCounted(t *testing.T) {
	endpoint := sending(t)
	defer endpoint.Close()
	meter, err := trace.NewMeter(t.Context(), "notes", redactor(), trace.Cumulative, trace.Options{})
	if err != nil {
		t.Fatal(err)
	}
	if meter.Temporality() != trace.Cumulative || meter.String() != "Meter(cumulative)" {
		t.Errorf("a meter of %s is shown as %s", meter.Temporality(), meter)
	}
	if taken, err := meter.Flush(t.Context(), endpoint, took); err != nil || taken != 0 {
		t.Errorf("a meter that counted nothing sent %d points: %v", taken, err)
	}
	counter, err := meter.Counter(t.Context(), "notes.made", "", "")
	if err != nil {
		t.Fatal(err)
	}
	histogram, err := meter.Histogram(t.Context(), "notes.length", "", "", nil)
	if err != nil {
		t.Fatal(err)
	}
	if counter.Name() != "notes.made" || counter.String() != "Counter(notes.made)" {
		t.Errorf("the counter %s is shown as %s", counter.Name(), counter)
	}
	if histogram.Name() != "notes.length" || histogram.String() != "Histogram(notes.length)" {
		t.Errorf("the histogram %s is shown as %s", histogram.Name(), histogram)
	}
	if err := counter.Add(t.Context(), 2); err != nil {
		t.Fatal(err)
	}
	if taken, err := meter.Flush(t.Context(), endpoint, took); err != nil || taken != 1 {
		t.Errorf("the collector took %d points: %v", taken, err)
	}
	if counts, err := meter.Counts(t.Context()); err != nil || counts.Sent != 1 {
		t.Errorf("the point sent is counted as %+v: %v", counts, err)
	}
	counter.Close()
	histogram.Close()
	meter.Close()
	for name, call := range map[string]func() error{
		"a count":     func() error { return counter.Add(t.Context(), 1) },
		"a measure":   func() error { return histogram.Record(t.Context(), 1) },
		"a counter":   func() error { _, err := meter.Counter(t.Context(), "a", "", ""); return err },
		"a histogram": func() error { _, err := meter.Histogram(t.Context(), "a", "", "", nil); return err },
		"the text":    func() error { _, err := meter.Prometheus(t.Context()); return err },
	} {
		if err := call(); !errors.Is(err, lunarlight.ErrRequest) {
			t.Errorf("%s of what is closed answers %v", name, err)
		}
	}
}

func TestNothingIsMadeOfWhatIsNotThere(t *testing.T) {
	endpoint := sending(t)
	defer endpoint.Close()
	_, errTracer := trace.NewTracer(t.Context(), "notes", nil, redactor(), trace.Options{})
	_, errLogger := trace.NewLogger(t.Context(), "notes", endpoint, nil, trace.Options{})
	_, errMeter := trace.NewMeter(t.Context(), "notes", nil, trace.Delta, trace.Options{})
	for name, err := range map[string]error{"a tracer": errTracer, "a logger": errLogger, "a meter": errMeter} {
		if !errors.Is(err, lunarlight.ErrRequest) {
			t.Errorf("%s of what is not there answers %v", name, err)
		}
	}
	ctx, cancel := context.WithCancel(t.Context())
	cancel()
	if read, err := trace.Received(ctx, nil); !errors.Is(err, context.Canceled) || read != nil {
		t.Errorf("a call given up answers %v: %v", read, err)
	}
}

func TestAStatusIsShownByItsCode(t *testing.T) {
	for code, status := range map[string]trace.Status{"unset": {}, "ok": trace.StatusOK, "error": trace.ErrorStatus("the disk is full")} {
		if status.Code() != code || status.String() != code || status.GoString() != "Status("+code+")" || fmt.Sprintf("%q", status) != code {
			t.Errorf("a status of %s is shown as %s, and to Go as %s", code, status, status.GoString())
		}
	}
}

// parent is a traceparent of a trace that is sampled.
const parent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"

func TestAContextIsCarriedOnInItsHeaders(t *testing.T) {
	stands := trace.SpanContext{
		TraceID: "4bf92f3577b34da6a3ce929d0e0e4736", SpanID: "00f067aa0ba902b7", Sampled: true,
		State: trace.NewTraceState([2]string{"vendor", "opaque"}, [2]string{"other", "more"}),
	}
	if stands.State.String() != "vendor=opaque,other=more" || stands.State.GoString() != "TraceState(vendor,other)" {
		t.Errorf("the state is shown as %s, and to Go as %s", stands.State, stands.State.GoString())
	}
	carried, err := stands.Carried(t.Context())
	want := []lunarlight.Header{{Name: "traceparent", Value: parent}, {Name: "tracestate", Value: "vendor=opaque,other=more"}}
	if err != nil || !slices.Equal(carried, want) {
		t.Errorf("the context is carried on in %v: %v", carried, err)
	}
	if carried, err := (trace.SpanContext{}).Carried(t.Context()); err == nil || carried != nil {
		t.Errorf("a context of no trace is carried on in %v", carried)
	}
}

// A span shorter than a millisecond keeps its length, and a clock that went
// back counted none.
func TestASpanEndsAsLongAfterItBeganAsItsClockCounted(t *testing.T) {
	endpoint := sending(t)
	defer endpoint.Close()
	began := time.Unix(1_800_000_000, 1_200_000)
	for lasted, ended := range map[time.Duration]string{
		0: "1800000000001000000", 300: "1800000000001000300", 2 * time.Second: "1800000002001000000", -time.Hour: "1800000000001000000",
	} {
		at := &clock{at: began}
		tracer, err := trace.NewTracer(t.Context(), "notes", endpoint, redactor(), trace.Options{Clock: at.now})
		if err != nil {
			t.Fatal(err)
		}
		span, err := tracer.Begin(t.Context(), "sweep", trace.Internal, nil)
		if err != nil || span == nil {
			t.Fatalf("no span was begun: %v", err)
		}
		at.at = began.Add(lasted)
		if err := span.End(t.Context()); err != nil {
			t.Fatal(err)
		}
		export, err := tracer.Take(t.Context())
		if err != nil || export == nil {
			t.Fatalf("nothing was taken: %v", err)
		}
		sent := string(export.Body())
		for name, want := range map[string]string{"startTimeUnixNano": "1800000000001000000", "endTimeUnixNano": ended} {
			if !strings.Contains(sent, `"`+name+`":"`+want+`"`) {
				t.Errorf("a span that lasted %v is not sent with the %s %s: %s", lasted, name, want, sent)
			}
		}
		tracer.Close()
	}
}
