package native

import (
	"errors"
	"strings"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

// An engine that cannot be started says so to each call, as a fault.

// replaced has the test start an engine of its own out of module.
func replaced(t *testing.T, module []byte) {
	t.Helper()
	unstarted(t)
	swap := func(other []byte) []byte {
		engine.mu.Lock()
		defer engine.mu.Unlock()
		held := binary
		binary = other
		return held
	}
	own := swap(module)
	t.Cleanup(func() { swap(own) })
}

// refusedAs holds that err is a fault that says message.
func refusedAs(t *testing.T, err error, message string) {
	t.Helper()
	if !errors.Is(err, lunarlight.ErrFault) || !strings.Contains(err.Error(), message) {
		t.Fatalf("%v is answered, and a fault that says %q is", err, message)
	}
}

func TestAnEngineThatIsNoModuleCannotBeCompiled(t *testing.T) {
	replaced(t, []byte("no module"))
	// A cache keeps no engine that cannot be compiled, and is gone without.
	if err := named(t.TempDir()); err != nil {
		t.Fatal(err)
	}
	for range 2 {
		refusedAs(t, Start(), "the engine cannot be compiled")
	}
	carried, err := Carries("secret")
	refusedAs(t, err, "the engine cannot be compiled")
	if carried {
		t.Fatal("an engine that cannot be compiled carries a component")
	}
}

func TestAnEngineThatImportsWhatThereIsNotCannotBeStarted(t *testing.T) {
	// A module that imports the function b of the module a, and no more.
	replaced(t, []byte("\x00asm\x01\x00\x00\x00\x01\x04\x01\x60\x00\x00\x02\x07\x01\x01a\x01b\x00\x00"))
	refusedAs(t, Start(), "the engine cannot be started")
}

func TestAnEngineWithNoRoomForItsAnswersIsNotStarted(t *testing.T) {
	if err := Start(); err != nil {
		t.Fatal(err)
	}
	// The page answers are written to is the first after those the engine
	// starts with.
	own := current().scratch / page
	unstarted(t)
	ceiling := memoryPages
	t.Cleanup(func() { memoryPages = ceiling })
	memoryPages = own
	refusedAs(t, Start(), "the engine's memory cannot grow by the page out-parameters are written to")
	if current() != nil {
		t.Fatal("an engine with no room for its answers is kept")
	}
}
