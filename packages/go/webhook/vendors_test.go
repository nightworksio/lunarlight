package webhook

import (
	"context"
	"errors"
	"slices"
	"testing"
)

func TestTheVendorsAreAskedOnceAndAgainWhereTheEngineCouldNotAnswer(t *testing.T) {
	vendors.Lock()
	kept := vendors.names
	vendors.names = nil
	vendors.Unlock()
	t.Cleanup(func() {
		vendors.Lock()
		vendors.names = kept
		vendors.Unlock()
	})
	done, cancel := context.WithCancel(t.Context())
	cancel()
	if names, err := Vendors(done); !errors.Is(err, context.Canceled) {
		t.Fatalf("a call given up answers %v, %v", names, err)
	}
	names, err := Vendors(t.Context())
	if err != nil || len(names) == 0 {
		t.Fatalf("the engine names the vendors %v: %v", names, err)
	}
	// Asked once: what was kept answers a call given up before it asks.
	if again, err := Vendors(done); err != nil || !slices.Equal(again, names) {
		t.Fatalf("the vendors kept are %v: %v", again, err)
	}
}
