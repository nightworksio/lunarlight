package engine_test

import (
	"errors"
	"testing"

	"github.com/nightworksio/lunarlight-go/engine"
)

func TestAStartedEngineTakesNoCache(t *testing.T) {
	for range 2 {
		if err := engine.Start(); err != nil {
			t.Fatalf("the engine does not start: %v", err)
		}
	}
	if err := engine.CacheIn(t.TempDir()); !errors.Is(err, engine.ErrStarted) {
		t.Fatalf("a cache named after the start answers %v", err)
	}
}
