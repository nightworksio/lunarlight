package native

import (
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

func TestAnInstanceThatCannotTellWhatItCarriesIsStartedAgain(t *testing.T) {
	engine.mu.Lock()
	defer engine.mu.Unlock()
	if _, err := started(); err != nil {
		t.Fatalf("the engine cannot be started: %v", err)
	}
	broke()
	carried, read := engine.carried, readVersions
	t.Cleanup(func() { readVersions = read })
	engine.carried = nil
	readVersions = func(*instance) (map[string]string, error) {
		return nil, fault("the engine names what it carries in words that are not JSON")
	}
	if _, err := started(); !errors.Is(err, lunarlight.ErrFault) {
		t.Fatalf("an instance that cannot tell what it carries answers %v", err)
	}
	if engine.current != nil || engine.carried != nil {
		t.Fatal("an instance that could not tell what it carries is kept")
	}
	readVersions = read
	if _, err := started(); err != nil {
		t.Fatalf("the next call does not start another instance: %v", err)
	}
	if len(engine.carried) != len(carried) {
		t.Fatalf("the next instance tells %d components, and the first told %d", len(engine.carried), len(carried))
	}
}
