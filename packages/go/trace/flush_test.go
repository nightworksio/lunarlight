package trace_test

import (
	"context"
	"crypto/rand"
	"errors"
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

// A flush sends what was held as it was called, in as many batches as that
// takes: what is told while it sends waits for the next, or a program that
// traces its own sending would send for ever.
func TestAFlushSendsNothingThatWasToldWhileItSent(t *testing.T) {
	endpoint := sending(t)
	defer endpoint.Close()
	options := trace.Options{Limits: trace.Limits{Batch: 2}}
	tracer, err := trace.NewTracer(t.Context(), "notes", endpoint, redactor(), options)
	if err != nil {
		t.Fatal(err)
	}
	defer tracer.Close()
	logger, err := trace.NewLogger(t.Context(), "notes", endpoint, redactor(), options)
	if err != nil {
		t.Fatal(err)
	}
	defer logger.Close()
	for name, told := range map[string]struct {
		tell    func() error
		flush   func(context.Context, trace.Send) (int, error)
		pending func(context.Context) (int, error)
	}{
		"a tracer": {func() error {
			span, err := tracer.Begin(t.Context(), "sweep", trace.Internal, nil)
			if err != nil {
				return err
			}
			defer span.Close()
			return span.End(t.Context())
		}, tracer.Flush, tracer.Pending},
		"a logger": {func() error { return logger.Emit(t.Context(), trace.SeverityInfo, "swept", nil) }, logger.Flush, logger.Pending},
	} {
		for _, each := range []struct{ held, requests int }{{2, 1}, {3, 2}} {
			for range each.held {
				if err := told.tell(); err != nil {
					t.Fatal(err)
				}
			}
			requests := 0
			taken, err := told.flush(t.Context(), func(context.Context, *trace.Export) (trace.Sent, error) {
				requests++
				return trace.Sent{Status: 200}, errors.Join(told.tell(), told.tell())
			})
			if err != nil || requests != each.requests {
				t.Errorf("%s that holds %d sends %d requests, with %v", name, each.held, requests, err)
			}
			if left, err := told.pending(t.Context()); err != nil || taken+left != each.held+2*requests {
				t.Errorf("%s that held %d sent %d and holds %d, with %v", name, each.held, taken, left, err)
			}
			if _, err := told.flush(t.Context(), took); err != nil {
				t.Fatal(err)
			}
		}
	}
}
