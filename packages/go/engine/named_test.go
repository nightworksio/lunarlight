package engine_test

import (
	"errors"
	"testing"

	"github.com/nightworksio/lunarlight-go/engine"
)

func TestAStartedEngineTakesNoCacheOnTheCallersWordEither(t *testing.T) {
	if err := engine.Start(); err != nil {
		t.Fatal(err)
	}
	if err := engine.CacheInUnchecked(t.TempDir()); !errors.Is(err, engine.ErrStarted) {
		t.Fatalf("a cache named after the start answers %v", err)
	}
}
