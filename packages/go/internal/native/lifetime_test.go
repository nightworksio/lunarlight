package native

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"runtime"
	"sync"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

// answering is how the host answers what a message of its own function
// asks.
type answering = func(question []byte) ([]byte, error)

// parse is a message that asks the host to write its one function, own,
// as the engine holds it.
func parse() (*Handle, error) {
	return Run(context.Background(), "messageformat", func(f *Frame) (*Handle, error) {
		return f.Made("lunarlight_message_parse", "lunarlight_message_free", f.Text("{|x| :own}"), f.Text("mf2"))
	})
}

// parsed is the message parse makes, which the test cannot go on without.
func parsed(t *testing.T) *Handle {
	t.Helper()
	handle, err := parse()
	if err != nil || handle == nil {
		t.Fatalf("the message is not parsed: %v", err)
	}
	return handle
}

// formatted is what message writes, its function own answered by ask.
func formatted(message *Handle, ask answering) (string, error) {
	return Run(context.Background(), "messageformat", func(f *Frame) (string, error) {
		request := map[string]any{"locale": "en", "arguments": map[string]any{}, "functions": []string{"own"}, "isolate": false}
		status, err := f.Call("lunarlight_message_format", f.Handle(message), f.JSON(request), f.OutBuffer(), f.OutTask())
		if err != nil {
			return "", err
		}
		if _, err := f.Asked(status, f.OutBuffer(), ask); err != nil {
			return "", err
		}
		written, err := f.TakeWhole()
		if err != nil {
			return "", err
		}
		var read struct {
			Text string `json:"text"`
		}
		if err := json.Unmarshal(written, &read); err != nil {
			return "", err
		}
		return read.Text, nil
	})
}

// answers is a host that has own write text.
func answers(text string) answering {
	return func([]byte) ([]byte, error) {
		return Marshal(map[string]string{"ok": text})
	}
}

// trapped has the engine write its answer past the end of its memory,
// which traps, as a call of an unsound engine would.
func trapped() error {
	_, err := Run(context.Background(), "messageformat", func(f *Frame) (struct{}, error) {
		_, err := f.Call("lunarlight_versions", Arg{math.MaxUint32 - 7})
		return struct{}{}, err
	})
	return err
}

// said holds err to an error of kind with message, exactly.
func said(t *testing.T, err error, kind, message string) {
	t.Helper()
	var failed *lunarlight.Error
	if !errors.As(err, &failed) || failed.Kind() != kind || failed.Error() != message {
		t.Fatalf("%v is answered, and a %s that says %q is", err, kind, message)
	}
}

// current is the instance calls go to.
func current() *instance {
	engine.mu.Lock()
	defer engine.mu.Unlock()
	return engine.current
}

// standing is what h holds, how many operations it is lent to, and whether a
// Close waits for the last of them, read under the engine's lock.
func standing(h *Handle) (ptr uint32, uses int, closing bool) {
	engine.mu.Lock()
	defer engine.mu.Unlock()
	return h.held.ptr, h.held.lent, h.held.closing
}

// free holds that nothing keeps the engine once an operation ended: a
// cleanup of the garbage collector may hold it a moment, and no longer.
func free(t *testing.T) {
	t.Helper()
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	if err := engine.mu.LockIn(ctx); err != nil {
		t.Fatalf("the engine is still held: %v", err)
	}
	engine.mu.Unlock()
}

const (
	// closed is what a handle closed is answered.
	closed = "the handle is closed"
	// brokeOff is what a handle of an instance that broke off is answered.
	brokeOff = "the engine broke off in an earlier call, and what this was made in went with it"
)

func TestAMessageAsksTheHost(t *testing.T) {
	message := parsed(t)
	defer message.Close()
	text, err := formatted(message, answers("y"))
	if err != nil || text != "y" {
		t.Fatalf("the message writes %q: %v", text, err)
	}
	free(t)
}

func TestATrapStartsTheEngineAfreshAndLosesWhatTheOldOneHeld(t *testing.T) {
	message := parsed(t)
	defer message.Close()
	before := current()
	said(t, trapped(), lunarlight.Fault, lunarlight.FaultSaid)
	if current() != nil {
		t.Fatal("the instance that trapped is kept")
	}
	free(t)
	_, err := formatted(message, answers("y"))
	said(t, err, lunarlight.Fault, brokeOff)
	if after := current(); after == nil || after == before {
		t.Fatal("the next call did not start another instance")
	}
	again := parsed(t)
	defer again.Close()
	if text, err := formatted(again, answers("y")); err != nil || text != "y" {
		t.Fatalf("the instance started afresh writes %q: %v", text, err)
	}
	message.Close()
	if ptr, _, _ := standing(message); ptr != 0 {
		t.Fatal("a handle of an instance that broke off still holds what it held")
	}
}

func TestAFunctionTheEngineLacksLosesNothing(t *testing.T) {
	message := parsed(t)
	defer message.Close()
	before := current()
	_, err := Run(context.Background(), "messageformat", func(f *Frame) (Status, error) {
		return f.Call("lunarlight_nothing", f.OutBuffer())
	})
	said(t, err, lunarlight.Fault, "the engine has no function lunarlight_nothing")
	if current() != before {
		t.Fatal("a function the engine lacks broke the instance off")
	}
	if text, err := formatted(message, answers("y")); err != nil || text != "y" {
		t.Fatalf("a handle made before writes %q: %v", text, err)
	}
}

func TestAHandleClosedIsRefused(t *testing.T) {
	message := parsed(t)
	before := current()
	message.Close()
	message.Close()
	var none *Handle
	none.Close()
	if current() != before {
		t.Fatal("closing a handle twice, or none, broke the instance off")
	}
	if ptr, uses, closing := standing(message); ptr != 0 || uses != 0 || closing {
		t.Fatalf("a handle closed holds %d, lent to %d, closing %v", ptr, uses, closing)
	}
	_, err := formatted(message, answers("y"))
	said(t, err, lunarlight.Request, closed)
	_, err = formatted(none, answers("y"))
	said(t, err, lunarlight.Request, closed)
	free(t)
}

func TestAHandleClosedWhileLentIsFreedByTheLastToEnd(t *testing.T) {
	message := parsed(t)
	asked, closedNow := make(chan struct{}), make(chan struct{})
	var during error
	var heldDuring uint32
	var lentDuring int
	var closingDuring bool
	done := make(chan struct{})
	var text string
	var err error
	go func() {
		defer close(done)
		text, err = formatted(message, func([]byte) ([]byte, error) {
			close(asked)
			<-closedNow
			heldDuring, lentDuring, closingDuring = standing(message)
			_, during = formatted(message, answers("z"))
			return Marshal(map[string]string{"ok": "y"})
		})
	}()
	<-asked
	message.Close()
	close(closedNow)
	<-done
	if err != nil || text != "y" {
		t.Fatalf("the operation the handle was lent to writes %q: %v", text, err)
	}
	if heldDuring == 0 || lentDuring != 1 || !closingDuring {
		t.Fatalf("a Close while lent held %d, lent to %d, closing %v", heldDuring, lentDuring, closingDuring)
	}
	said(t, during, lunarlight.Request, closed)
	if ptr, uses, _ := standing(message); ptr != 0 || uses != 0 {
		t.Fatalf("the last operation to end left %d held, lent to %d", ptr, uses)
	}
	_, err = formatted(message, answers("y"))
	said(t, err, lunarlight.Request, closed)
	free(t)
}

func TestAnAskMayCallTheEngine(t *testing.T) {
	message, other := parsed(t), parsed(t)
	defer message.Close()
	defer other.Close()
	var inner string
	var innerErr error
	text, err := formatted(message, func([]byte) ([]byte, error) {
		inner, innerErr = formatted(other, answers("z"))
		return Marshal(map[string]string{"ok": "y"})
	})
	if err != nil || text != "y" || innerErr != nil || inner != "z" {
		t.Fatalf("the operation writes %q: %v, and the one its ask makes %q: %v", text, err, inner, innerErr)
	}
	free(t)
}

func TestAnAskThatRefusesGivesTheOperationUp(t *testing.T) {
	message := parsed(t)
	defer message.Close()
	refused := errors.New("refused")
	_, err := formatted(message, func([]byte) ([]byte, error) { return nil, refused })
	if err != refused {
		t.Fatalf("an ask that refuses answers %v", err)
	}
	free(t)
	if _, uses, _ := standing(message); uses != 0 {
		t.Fatalf("the handle is lent to %d after the operation ended", uses)
	}
	if text, err := formatted(message, answers("y")); err != nil || text != "y" {
		t.Fatalf("the next operation writes %q: %v", text, err)
	}
}

func TestAnAskThatPanicsLetsGoOfTheEngine(t *testing.T) {
	message := parsed(t)
	defer message.Close()
	before := current()
	type thrown struct{ by string }
	panicked := func() (recovered any) {
		defer func() { recovered = recover() }()
		_, _ = formatted(message, func([]byte) ([]byte, error) { panic(thrown{by: "ask"}) })
		return nil
	}()
	if panicked != (thrown{by: "ask"}) {
		t.Fatalf("the panic of ask goes on as %v", panicked)
	}
	free(t)
	if _, uses, _ := standing(message); uses != 0 {
		t.Fatalf("the handle is lent to %d after the operation ended", uses)
	}
	if current() != before {
		t.Fatal("a panic of ask broke the instance off")
	}
	if text, err := formatted(message, answers("y")); err != nil || text != "y" {
		t.Fatalf("the next operation writes %q: %v", text, err)
	}
}

func TestAnInstanceThatBreaksOffWhileTheHostAnswersIsGone(t *testing.T) {
	message := parsed(t)
	defer message.Close()
	var trap error
	_, err := formatted(message, func([]byte) ([]byte, error) {
		trap = trapped()
		return Marshal(map[string]string{"ok": "y"})
	})
	said(t, trap, lunarlight.Fault, lunarlight.FaultSaid)
	said(t, err, lunarlight.Fault, brokeOff)
	free(t)
	if _, uses, _ := standing(message); uses != 0 {
		t.Fatalf("the handle is lent to %d after the operation ended", uses)
	}
	again := parsed(t)
	defer again.Close()
	if text, err := formatted(again, answers("y")); err != nil || text != "y" {
		t.Fatalf("the instance started afresh writes %q: %v", text, err)
	}
}

func TestAHandleNobodyHoldsIsFreed(t *testing.T) {
	kept := parsed(t).held
	before := current()
	for deadline := time.Now().Add(30 * time.Second); ; {
		runtime.GC()
		engine.mu.Lock()
		ptr := kept.ptr
		engine.mu.Unlock()
		if ptr == 0 {
			break
		}
		if time.Now().After(deadline) {
			t.Fatal("a handle nobody holds is never freed")
		}
		time.Sleep(10 * time.Millisecond)
	}
	if current() != before {
		t.Fatal("freeing a handle nobody holds broke the instance off")
	}
}

// writes has a message of its own, and the one every goroutine shares, each
// write want, which no other goroutine has written, and is whether it had one
// of its own.
func writes(t *testing.T, shared *Handle, want string) bool {
	own, err := parse()
	if err != nil || own == nil {
		t.Errorf("goroutine %s parses no message: %v", want, err)
		return false
	}
	defer own.Close()
	text, err := formatted(own, answers(want))
	if err != nil || text != want {
		t.Errorf("goroutine %s writes %q with its own message: %v", want, text, err)
	}
	text, err = formatted(shared, func([]byte) ([]byte, error) {
		if carried, err := Carries("messageformat"); err != nil || !carried {
			return nil, fmt.Errorf("the engine does not carry messageformat: %w", err)
		}
		return Marshal(map[string]string{"ok": want})
	})
	if err != nil || text != want {
		t.Errorf("goroutine %s writes %q with the shared message: %v", want, text, err)
	}
	return true
}

func TestTheEngineIsUsedFromManyGoroutinesAtOnce(t *testing.T) {
	shared := parsed(t)
	const goroutines, rounds = 16, 8
	var wg sync.WaitGroup
	for g := range goroutines {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for r := range rounds {
				if !writes(t, shared, fmt.Sprintf("%d.%d", g, r)) {
					return
				}
			}
		}()
	}
	wg.Wait()
	free(t)
	if ptr, uses, _ := standing(shared); ptr == 0 || uses != 0 {
		t.Fatalf("the shared message holds %d, lent to %d, once every goroutine is done", ptr, uses)
	}
	shared.Close()
	if ptr, _, _ := standing(shared); ptr != 0 {
		t.Fatal("the shared message is not freed by its Close")
	}
}
