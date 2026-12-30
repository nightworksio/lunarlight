package trace_test

import (
	"context"
	"crypto/rand"
	"testing"

	"github.com/nightworksio/lunarlight-go/trace"
)

// A flush hands its context to the sender, and settles what the sender
// answered whether or not that context was given up while it sent.

// flushed is the key of the value a flush's context carries to its sender.
type flushed struct{}

// ended is a tracer holding one span that ended.
func ended(t *testing.T) *trace.Tracer {
	t.Helper()
	tracer := tracerDrawingFrom(t, rand.Reader)
	span, err := tracer.Begin(t.Context(), "sweep", trace.Internal, nil)
	if err != nil || span == nil {
		t.Fatalf("no span was begun: %v", err)
	}
	defer span.Close()
	if err := span.End(t.Context()); err != nil {
		t.Fatal(err)
	}
	return tracer
}

func TestAFlushHandsItsContextToTheSender(t *testing.T) {
	tracer := ended(t)
	ctx := context.WithValue(t.Context(), flushed{}, "this flush")
	var seen any
	taken, err := tracer.Flush(ctx, func(ctx context.Context, _ *trace.Export) (trace.Sent, error) {
		seen = ctx.Value(flushed{})
		return trace.Sent{Status: 200}, nil
	})
	if err != nil || taken != 1 {
		t.Fatalf("the collector took %d spans: %v", taken, err)
	}
	if seen != "this flush" {
		t.Fatalf("the sender was handed a context carrying %v", seen)
	}
}

func TestWhatWasSentIsSettledThoughTheFlushWasGivenUp(t *testing.T) {
	tracer := ended(t)
	ctx, cancel := context.WithCancel(t.Context())
	_, err := tracer.Flush(ctx, func(context.Context, *trace.Export) (trace.Sent, error) {
		cancel()
		return trace.Sent{}, &trace.UnansweredError{Why: trace.TimedOut}
	})
	if err == nil {
		t.Fatal("a span the collector never answered is taken")
	}
	counts, err := tracer.Counts(t.Context())
	if err != nil || counts.Failed != 1 {
		t.Fatalf("the span sent as the flush was given up is counted as %+v: %v", counts, err)
	}
}
