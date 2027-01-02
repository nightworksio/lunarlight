package trace_test

import (
	"bytes"
	"context"
	"encoding/hex"
	"errors"
	"io"
	"testing"
	"testing/iotest"

	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/trace"
)

// A span's ids are drawn from 24 bytes read whole, however many reads the
// source takes to give them, and a span is not begun only where the source
// fails.

// tracerDrawingFrom is a tracer whose spans' ids are drawn from random.
func tracerDrawingFrom(t *testing.T, random io.Reader) *trace.Tracer {
	t.Helper()
	endpoint, err := trace.JSONEndpoint(context.Background(), secret.New(collector))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(endpoint.Close)
	tracer, err := trace.NewTracer(context.Background(), "notes", endpoint, redactor(), trace.Options{Random: random})
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(tracer.Close)
	return tracer
}

func TestASourceThatGivesOneByteAtATimeBeginsASpan(t *testing.T) {
	drawn, _ := hex.DecodeString("4bf92f3577b34da6a3ce929d0e0e473600f067aa0ba902b7")
	tracer := tracerDrawingFrom(t, iotest.OneByteReader(bytes.NewReader(drawn)))
	span, err := tracer.Begin(context.Background(), "sweep", trace.Internal, nil)
	if err != nil || span == nil {
		t.Fatalf("a span drawn a byte at a time was not begun: %v", err)
	}
	defer span.Close()
	stands, err := span.Context(context.Background())
	if err != nil {
		t.Fatal(err)
	}
	if stands.TraceID != "4bf92f3577b34da6a3ce929d0e0e4736" || stands.SpanID != "00f067aa0ba902b7" {
		t.Fatalf("the span's ids are %s and %s, and not the bytes drawn", stands.TraceID, stands.SpanID)
	}
}

func TestASourceThatFailsBeginsNoSpanAndIsCounted(t *testing.T) {
	tracer := tracerDrawingFrom(t, iotest.ErrReader(errors.New("no randomness here")))
	span, err := tracer.Begin(context.Background(), "sweep", trace.Internal, nil)
	if err != nil || span != nil {
		t.Fatalf("a source that fails began %v: %v", span, err)
	}
	counts, err := tracer.Counts(context.Background())
	if err != nil || counts.Undrawn != 1 {
		t.Fatalf("a span not begun is counted as %+v: %v", counts, err)
	}
}
