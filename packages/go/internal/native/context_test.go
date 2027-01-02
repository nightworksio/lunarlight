package native

import (
	"context"
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

// nothing is an operation of secret that calls nothing.
func nothing(ctx context.Context) error {
	_, err := Run(ctx, "secret", func(*Frame) (struct{}, error) { return struct{}{}, nil })
	return err
}

// givenUpBy is whether err is a call given up, by cause.
func givenUpBy(err, cause error) bool {
	return errors.Is(err, lunarlight.ErrUnanswered) && errors.Is(err, cause)
}

func TestACallGivenUpWhileItWaitsForTheEngineIsNotMade(t *testing.T) {
	if err := Start(); err != nil {
		t.Fatalf("the engine does not start: %v", err)
	}
	engine.mu.Lock()
	ctx, cancel := context.WithCancel(context.Background())
	waited := make(chan error, 1)
	go func() { waited <- nothing(ctx) }()
	cancel()
	err := <-waited
	engine.mu.Unlock()
	if !givenUpBy(err, context.Canceled) {
		t.Fatalf("a call given up while it waits answers %v", err)
	}
	if err := nothing(context.Background()); err != nil {
		t.Fatalf("the engine does not answer after a call given up: %v", err)
	}
}

func TestAContextDoneBeforeTheCallTakesNoEngine(t *testing.T) {
	ctx, cancel := context.WithCancel(context.Background())
	cancel()
	for range 32 {
		// The engine is free, so a select alone would take it half of the
		// times.
		if err := nothing(ctx); !givenUpBy(err, context.Canceled) {
			t.Fatalf("a call whose context is done answers %v", err)
		}
	}
	if err := nothing(context.Background()); err != nil {
		t.Fatalf("the engine is left held: %v", err)
	}
}

func TestACallThatFailsAfterItWasGivenUpBreaksTheInstance(t *testing.T) {
	ctx, cancel := context.WithCancel(context.Background())
	var before *instance
	_, err := Run(ctx, "secret", func(f *Frame) (struct{}, error) {
		before = f.inst
		cancel()
		// What is past the end of the memory traps, as the engine does
		// where its context is done while it works.
		_, err := f.call("lunarlight_buffer_free", 0xffff0000, 64)
		return struct{}{}, err
	})
	if !givenUpBy(err, context.Canceled) {
		t.Fatalf("a call given up while the engine works answers %v", err)
	}
	engine.mu.Lock()
	broken := engine.current != before
	engine.mu.Unlock()
	if !broken {
		t.Fatal("the instance a call was given up in is kept")
	}
	if err := nothing(context.Background()); err != nil {
		t.Fatalf("the next call does not start another instance: %v", err)
	}
}

func TestWhatAGivenUpCallLentIsFreedInItsInstance(t *testing.T) {
	ctx, cancel := context.WithCancel(context.Background())
	var before *instance
	_, err := Run(ctx, "secret", func(f *Frame) (struct{}, error) {
		before = f.inst
		f.Bytes([]byte("lent"))
		cancel()
		return struct{}{}, f.err
	})
	if err != nil {
		t.Fatalf("a call given up after its engine answered answers %v", err)
	}
	engine.mu.Lock()
	kept := engine.current == before
	engine.mu.Unlock()
	if !kept {
		t.Fatal("freeing what a given-up call lent broke the instance")
	}
	if err := nothing(context.Background()); err != nil {
		t.Fatalf("the engine does not answer after it: %v", err)
	}
}
