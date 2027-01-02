package native

import (
	"context"
	"errors"
	"fmt"
	"slices"
	"testing"

	"github.com/tetratelabs/wazero/api"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

// What the library hands over is handed back to it once, and what it did not
// hand over is not: each test here has the library hand over what the test
// makes up, and writes down what it is handed back.

// play is what a function of the engine does in place of its own.
type play = func(inst *instance, params []uint64) []uint64

// released is what the library is handed back of what a test makes up, which
// stands in the page out-parameters are written to, from at on, where the
// library hands nothing out.
type released struct {
	page, at uint32
	calls    []string
}

// releasing is the call of the function name that frees, with what it is
// handed, as it is written down.
func releasing(name string, params ...uint32) string { return fmt.Sprintf("%s%v", name, params) }

// are holds what was handed back so far to want, in that order.
func (r *released) are(t *testing.T, when string, want ...string) {
	t.Helper()
	if !slices.Equal(r.calls, want) {
		t.Errorf("%s, %v is handed back, and %v is to be", when, r.calls, want)
	}
}

// script has the engine's function name do what does says until t ends: what
// a frame lent is freed at its End, and a handle after.
func script(t *testing.T, inst *instance, name string, does func(own api.Function, params []uint64) []uint64) {
	t.Helper()
	own := inst.function(name)
	inst.functions[name] = scripted{Function: own, does: func(params []uint64) []uint64 { return does(own, params) }}
	t.Cleanup(func() {
		engine.mu.Lock()
		defer engine.mu.Unlock()
		inst.functions[name] = own
	})
}

// played has the engine do what plays says, and writes down what each of
// frees is handed that the test made up, or that is nothing. What the library
// did hand out, such as a handle the garbage collector found, is freed.
func played(t *testing.T, plays map[string]play, frees ...string) *released {
	t.Helper()
	kept := &released{}
	_, err := Run(context.Background(), "secret", func(f *Frame) (struct{}, error) {
		inst := f.inst
		kept.page, kept.at = inst.scratch, inst.scratch+page/2
		for name, does := range plays {
			script(t, inst, name, func(_ api.Function, params []uint64) []uint64 { return does(inst, params) })
		}
		for _, name := range frees {
			script(t, inst, name, func(own api.Function, params []uint64) []uint64 {
				if ptr := uint32(params[0]); ptr != 0 && (ptr < kept.page || ptr >= kept.page+page) {
					_, _ = own.Call(background, params...)
					return nil
				}
				kept.calls = append(kept.calls, fmt.Sprintf("%s%v", name, params))
				return nil
			})
		}
		return struct{}{}, nil
	})
	if err != nil {
		t.Fatal(err)
	}
	return kept
}

// put writes numbers one after the other, from at on.
func put(inst *instance, at uint64, numbers ...uint32) {
	for place, number := range numbers {
		inst.memory.WriteUint32Le(uint32(at)+uint32(place)*word, number)
	}
}

func TestABufferTheLibraryWroteIsHandedBackOnceAndAnAbsentOneNever(t *testing.T) {
	const text = "abc"
	for name, answer := range map[string]struct {
		there bool
		size  uint32
	}{
		"a text":        {true, uint32(len(text))},
		"an empty text": {true, 0},
		"no text":       {false, uint32(len(text))},
	} {
		t.Run(name, func(t *testing.T) {
			var ptr uint32
			back := played(t, map[string]play{
				"lunarlight_versions": func(inst *instance, params []uint64) []uint64 {
					inst.memory.Write(inst.scratch+page/2, []byte(text))
					put(inst, params[0], ptr, answer.size)
					return []uint64{uint64(Done)}
				},
			}, "lunarlight_buffer_free")
			var want []string
			if answer.there {
				ptr = back.at
				want = append(want, releasing("lunarlight_buffer_free", ptr, answer.size))
			}
			_, err := Run(context.Background(), "secret", func(f *Frame) (struct{}, error) {
				read, there, err := f.OptionalOf("lunarlight_versions")
				if there != answer.there || there && read != text[:answer.size] {
					t.Errorf("%s is read as %q, there: %t", name, read, there)
				}
				back.are(t, "once it is read", want...)
				return struct{}{}, err
			})
			if err != nil {
				t.Error(err)
			}
			back.are(t, "after the operation", want...)
		})
	}
}

func TestWhatAnOperationLentAndOwnsIsHandedBackAtItsEnd(t *testing.T) {
	back := played(t, map[string]play{
		"lunarlight_buffer_new": func(inst *instance, params []uint64) []uint64 {
			put(inst, params[1], inst.scratch+page/2, uint32(params[0]))
			return []uint64{uint64(Done)}
		},
		"lunarlight_secret_new": func(inst *instance, params []uint64) []uint64 {
			put(inst, params[4], inst.scratch+page/2+64)
			return []uint64{uint64(Done)}
		},
	}, "lunarlight_buffer_free", "lunarlight_secret_free")
	_, err := Run(context.Background(), "secret", func(f *Frame) (struct{}, error) {
		made := f.Own("lunarlight_secret_new", "lunarlight_secret_free", f.Text("abc"), f.Text(""))
		if made != back.at+64 {
			t.Errorf("the handle is %d, and was made at %d", made, back.at+64)
		}
		back.are(t, "within the operation")
		return struct{}{}, f.err
	})
	if err != nil {
		t.Error(err)
	}
	back.are(t, "after the operation",
		releasing("lunarlight_secret_free", back.at+64), releasing("lunarlight_buffer_free", back.at, 3))
}

func TestAHandleIsHandedBackOnceAndNoneNever(t *testing.T) {
	var ptr uint32
	back := played(t, map[string]play{
		"lunarlight_secret_new": func(inst *instance, params []uint64) []uint64 {
			put(inst, params[4], ptr)
			return []uint64{uint64(Done)}
		},
	}, "lunarlight_secret_free")
	made := func() *Handle {
		handle, err := Run(context.Background(), "secret", func(f *Frame) (*Handle, error) {
			return f.Made("lunarlight_secret_new", "lunarlight_secret_free", f.Text(""), f.Text(""))
		})
		if err != nil {
			t.Fatal(err)
		}
		return handle
	}
	if none := made(); none != nil {
		t.Errorf("a handle that was not made is %v", none)
	}
	ptr = back.at
	handle := made()
	back.are(t, "while it is held")
	_, err := Run(context.Background(), "secret", func(f *Frame) (struct{}, error) {
		f.Handle(handle)
		f.Free(handle)
		back.are(t, "while it is lent")
		return struct{}{}, f.err
	})
	if err != nil {
		t.Error(err)
	}
	once := releasing("lunarlight_secret_free", ptr)
	back.are(t, "once the operation it was lent to ended", once)
	handle.Close()
	back.are(t, "after it is closed again", once)
}

func TestAFailureTheLibraryWroteIsHandedBackOnce(t *testing.T) {
	back := played(t, map[string]play{
		"lunarlight_versions": func(inst *instance, params []uint64) []uint64 {
			kind := inst.scratch + page/2
			inst.memory.Write(kind, []byte(lunarlight.Request))
			put(inst, params[1], kind, uint32(len(lunarlight.Request)), 0, 0, 0, 0, 0, 0)
			return []uint64{uint64(Failed)}
		},
	}, "lunarlight_failure_free", "lunarlight_buffer_free")
	_, err := Run(context.Background(), "secret", versionsOf)
	if !errors.Is(err, lunarlight.ErrRequest) {
		t.Errorf("the failure is %v", err)
	}
	back.are(t, "once it is read", releasing("lunarlight_failure_free", back.page+slotFailure))
}

func TestATaskIsHandedBackUnlessItIsHandedItsAnswer(t *testing.T) {
	for name, test := range map[string]struct {
		ask    answering
		handed bool
	}{
		"an answer": {func([]byte) ([]byte, error) { return []byte("{}"), nil }, true},
		"a refusal": {func([]byte) ([]byte, error) { return nil, errors.New("refused") }, false},
		"a panic":   {func([]byte) ([]byte, error) { panic("asked") }, false},
	} {
		t.Run(name, func(t *testing.T) {
			back := played(t, map[string]play{
				"lunarlight_task_question": func(inst *instance, params []uint64) []uint64 {
					put(inst, params[1], inst.scratch+page/2, 0)
					return []uint64{uint64(Done)}
				},
				"lunarlight_task_answer": func(*instance, []uint64) []uint64 { return []uint64{uint64(Done)} },
			}, "lunarlight_task_free")
			task := back.at + 64
			func() {
				defer func() { _ = recover() }()
				_, _ = Run(context.Background(), "secret", func(f *Frame) (Status, error) {
					put(f.inst, f.OutTask()[0], task)
					return f.Asked(Asks, f.OutBuffer(), test.ask)
				})
			}()
			if test.handed {
				back.are(t, "once it is answered")
			} else {
				back.are(t, "once it is given up", releasing("lunarlight_task_free", task))
			}
		})
	}
}
