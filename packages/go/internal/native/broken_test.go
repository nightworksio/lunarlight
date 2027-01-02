package native

import (
	"context"
	"errors"
	"math"
	"slices"
	"testing"
	"time"

	"github.com/tetratelabs/wazero/api"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

// What an engine that is not sound answers is a fault: none is built so, so
// each test here has one function of the engine do what it never does.

// beyond is an address past the end of the memory.
const beyond = math.MaxUint32 - 63

// scripted is a function of the engine that does what a test says, and not
// what the engine does.
type scripted struct {
	api.Function
	does func(params []uint64) []uint64
}

// Call does what the test says.
func (s scripted) Call(_ context.Context, params ...uint64) ([]uint64, error) {
	return s.does(params), nil
}

// scripting is what work comes to while the library's function name does
// what does says, and its function that frees frees nothing, as it would be
// handed what the library never made.
func scripting[T any](name, freeing string, does func(f *Frame, params []uint64) []uint64, work func(f *Frame) (T, error)) (T, error) {
	return Run(context.Background(), "secret", func(f *Frame) (T, error) {
		for scripts, does := range map[string]func(params []uint64) []uint64{
			name:    func(params []uint64) []uint64 { return does(f, params) },
			freeing: func([]uint64) []uint64 { return nil },
		} {
			own := f.inst.function(scripts)
			f.inst.functions[scripts] = scripted{Function: own, does: does}
			defer func() { f.inst.functions[scripts] = own }()
		}
		return work(f)
	})
}

// versionsOf asks the engine what it carries, as a text.
func versionsOf(f *Frame) (string, error) { return f.TextOf("lunarlight_versions") }

func TestAnAnswerThatIsNoStatusIsAFault(t *testing.T) {
	for message, results := range map[string][]uint64{
		"the engine's lunarlight_versions answers no status":             nil,
		"the engine's lunarlight_versions answers a status there is not": {7},
	} {
		_, err := scripting("lunarlight_versions", "lunarlight_buffer_free",
			func(*Frame, []uint64) []uint64 { return results }, versionsOf)
		said(t, err, lunarlight.Fault, message)
	}
}

func TestAnAnswerThatIsNotWhereItIsSaidToBeIsAFault(t *testing.T) {
	for message, pointer := range map[string]uint32{
		pastTheEnd: beyond,
		"the engine answered nothing where it always answers": 0,
	} {
		_, err := scripting("lunarlight_versions", "lunarlight_buffer_free",
			func(f *Frame, params []uint64) []uint64 {
				f.inst.memory.WriteUint32Le(uint32(params[0]), pointer)
				f.inst.memory.WriteUint32Le(uint32(params[0])+word, 64)
				return []uint64{uint64(Done)}
			}, versionsOf)
		said(t, err, lunarlight.Fault, message)
	}
}

func TestAnAnswerThatIsNotThereIsNoJSON(t *testing.T) {
	_, err := scripting("lunarlight_versions", "lunarlight_buffer_free",
		func(f *Frame, params []uint64) []uint64 {
			f.inst.memory.WriteUint32Le(uint32(params[0]), 0)
			return []uint64{uint64(Done)}
		},
		func(f *Frame) (any, error) { return JSONOf[any](f, "lunarlight_versions") })
	said(t, err, lunarlight.Fault, "the engine answered nothing where it always answers")
}

func TestAFailureIsTheOneThatIsWrittenOrAFaultWhereItCannotBeRead(t *testing.T) {
	// A part that is said to be past the end of the memory.
	const unreachable = "past the memory"
	for name, failure := range map[string]struct {
		kind, detail, said string
		want               error
	}{
		"nothing beside its kind":              {lunarlight.Request, "", "", lunarlight.ErrRequest},
		"a detail and what was said":           {lunarlight.Request, "{}", "{}", lunarlight.ErrRequest},
		"a kind past the memory":               {unreachable, "", "", lunarlight.ErrFault},
		"a detail past the memory":             {lunarlight.Request, unreachable, "{}", lunarlight.ErrFault},
		"a detail that is no JSON":             {lunarlight.Request, "no JSON", "{}", lunarlight.ErrFault},
		"what was said past the memory":        {lunarlight.Request, "{}", unreachable, lunarlight.ErrFault},
		"what was said written as no JSON":     {lunarlight.Request, "{}", "no JSON", lunarlight.ErrFault},
		"what was said alone, and not as JSON": {lunarlight.Request, "", "no JSON", lunarlight.ErrFault},
	} {
		_, err := scripting("lunarlight_versions", "lunarlight_failure_free",
			func(f *Frame, params []uint64) []uint64 {
				at, next := uint32(params[len(params)-1]), f.inst.scratch+page/2
				for place, text := range []string{failure.kind, "", failure.detail, failure.said} {
					part, ptr := at+uint32(place)*sizeBuffer, next
					switch text {
					case "":
						ptr = 0
					case unreachable:
						ptr = beyond
					default:
						f.inst.memory.Write(next, []byte(text))
						next += uint32(len(text))
					}
					f.inst.memory.WriteUint32Le(part, ptr)
					f.inst.memory.WriteUint32Le(part+word, uint32(len(text)))
				}
				return []uint64{uint64(Failed)}
			}, versionsOf)
		if !errors.Is(err, failure.want) {
			t.Errorf("a failure of %s answers %v", name, err)
		}
	}
}

func TestANumberAFlagAndATextAreReadWhereTheCallWroteThem(t *testing.T) {
	const name, text = "lunarlight_versions", "kept"
	for _, number := range []uint8{0, 1, 7} {
		_, err := scripting(name, "lunarlight_buffer_free",
			func(f *Frame, params []uint64) []uint64 {
				out, kept := uint32(params[0]), f.inst.scratch+page/2
				switch params[0] {
				case f.OutBool()[0]:
					f.inst.memory.WriteByte(out, number)
				case f.OutSize()[0]:
					f.inst.memory.WriteUint32Le(out, 1<<16+uint32(number))
				default:
					f.inst.memory.Write(kept, []byte(text))
					f.inst.memory.WriteUint32Le(out, kept)
					f.inst.memory.WriteUint32Le(out+word, uint32(len(text)))
				}
				return []uint64{uint64(Done)}
			},
			func(f *Frame) (struct{}, error) {
				small, smallErr := f.U8Of(name)
				flag, flagErr := f.BoolOf(name)
				size, sizeErr := f.SizeOf(name)
				read, readErr := f.StrOf(name)
				if small != number || flag != (number != 0) || f.Flag() != flag || size != 1<<16+uint32(number) || read != text {
					t.Errorf("%d is read as %d, as the flag %t and then %t, and as the size %d, beside the text %q",
						number, small, flag, f.Flag(), size, read)
				}
				return struct{}{}, errors.Join(smallErr, flagErr, sizeErr, readErr)
			})
		if err != nil {
			t.Error(err)
		}
	}
}

func TestABufferPastTheMemoryIsNotWritten(t *testing.T) {
	_, err := scripting("lunarlight_buffer_new", "lunarlight_buffer_free",
		func(f *Frame, params []uint64) []uint64 {
			f.inst.memory.WriteUint32Le(uint32(params[1]), beyond)
			return []uint64{uint64(Done)}
		},
		func(f *Frame) (string, error) {
			lent := f.Bytes(make([]byte, 128))
			if lent[0] != 0 || lent[1] != 0 {
				t.Errorf("a buffer past the memory is lent as %v", lent)
			}
			return versionsOf(f)
		})
	said(t, err, lunarlight.Fault, "the engine handed out a buffer past the end of its memory")
}

func TestAnOperationGoesNoFurtherOnceItsInstanceBrokeOff(t *testing.T) {
	for name, lends := range map[string]func(f *Frame) Arg{
		"bytes":   func(f *Frame) Arg { return f.Bytes([]byte("a")) },
		"numbers": func(f *Frame) Arg { return f.Numbers([]uint32{1}) },
		"nothing": func(*Frame) Arg { return nil },
	} {
		t.Run(name, func(t *testing.T) {
			_, err := Run(context.Background(), "secret", func(f *Frame) (string, error) {
				_, trap := f.Call("lunarlight_versions", Arg{math.MaxUint32 - 7})
				said(t, trap, lunarlight.Fault, lunarlight.FaultSaid)
				lends(f)
				return versionsOf(f)
			})
			said(t, err, lunarlight.Fault, brokeOff)
			free(t)
		})
	}
}

func TestACallThatFailsAnswersNothingElse(t *testing.T) {
	_, err := Run(context.Background(), "secret", func(f *Frame) (struct{}, error) {
		const absent, message = "lunarlight_nothing", "the engine has no function lunarlight_nothing"
		made, err := f.Made(absent, "lunarlight_secret_free")
		said(t, err, lunarlight.Fault, message)
		text, err := f.TextOf(absent)
		said(t, err, lunarlight.Fault, message)
		optional, there, err := f.OptionalOf(absent)
		said(t, err, lunarlight.Fault, message)
		named, err := f.StrOf(absent)
		said(t, err, lunarlight.Fault, message)
		flag, err := f.BoolOf(absent)
		said(t, err, lunarlight.Fault, message)
		size, err := f.SizeOf(absent)
		said(t, err, lunarlight.Fault, message)
		read, err := JSONOf[*int](f, absent)
		said(t, err, lunarlight.Fault, message)
		asked, err := JSONAsking[*int](f, nil, absent)
		said(t, err, lunarlight.Fault, message)
		if made != nil || text != "" || optional != "" || there || named != "" || flag || size != 0 || read != nil || asked != nil {
			t.Error("a call that failed answers something")
		}
		return struct{}{}, nil
	})
	if err != nil {
		t.Fatal(err)
	}
}

func TestTheFirstFailureOfAnOperationIsKept(t *testing.T) {
	_, err := Run(context.Background(), "secret", func(f *Frame) (string, error) {
		if made := f.Own("lunarlight_nothing", "lunarlight_secret_free"); made != 0 {
			t.Errorf("a handle that was not made is %d", made)
		}
		f.JSON(math.NaN())
		return versionsOf(f)
	})
	said(t, err, lunarlight.Fault, "the engine has no function lunarlight_nothing")
}

func TestACallMadeBeforeAnotherFailsTheOneAfterIt(t *testing.T) {
	_, err := Run(context.Background(), "secret", func(f *Frame) (string, error) {
		f.Do("lunarlight_nothing")
		return versionsOf(f)
	})
	said(t, err, lunarlight.Fault, "the engine has no function lunarlight_nothing")
}

func TestAValueJSONCannotWriteIsARequest(t *testing.T) {
	_, err := Run(context.Background(), "secret", func(f *Frame) (string, error) {
		if lent := f.JSON(math.NaN()); lent[0] != 0 || lent[1] != 0 {
			t.Errorf("a value JSON cannot write is lent as %v", lent)
		}
		return versionsOf(f)
	})
	said(t, err, lunarlight.Request, "the request cannot be written as JSON: json: unsupported value: NaN")
}

func TestAnEmptyTextThatIsPresentIsATextAndNotNone(t *testing.T) {
	for _, name := range []string{"", "NAMED"} {
		shown, err := Run(context.Background(), "secret", func(f *Frame) (string, error) {
			made := f.Own("lunarlight_secret_new", "lunarlight_secret_free", f.Text("value"), f.Present(name))
			text, there, err := f.OptionalOf("lunarlight_secret_name", Arg{uint64(made)})
			if !there {
				t.Errorf("the name %q is none", name)
			}
			return text, err
		})
		if err != nil || shown != name {
			t.Errorf("the name %q is read back as %q: %v", name, shown, err)
		}
	}
}

func TestNoHandleIsNothingToFree(t *testing.T) {
	_, err := Run(context.Background(), "secret", func(f *Frame) (struct{}, error) {
		f.Free(nil)
		return struct{}{}, nil
	})
	if err != nil {
		t.Fatal(err)
	}
	free(t)
}

func TestAPlaceIsOneOfWhatIsListedOrAFault(t *testing.T) {
	listed := []string{"first", "last"}
	for place, want := range listed {
		if found, err := At(listed, place); err != nil || found != want {
			t.Errorf("the place %d is %q: %v", place, found, err)
		}
	}
	for _, place := range []int{-1, 2, 3} {
		if found, err := At(listed, place); !errors.Is(err, lunarlight.ErrFault) || found != "" {
			t.Errorf("the place %d is %q: %v", place, found, err)
		}
	}
}

func TestThePlacesNamedAreOfWhatIsListedOrAFault(t *testing.T) {
	listed := []string{"first", "last"}
	if found, err := AllAt(listed, []int{1, 0, 1}); err != nil || !slices.Equal(found, []string{"last", "first", "last"}) {
		t.Errorf("the places name %v: %v", found, err)
	}
	if found, err := AllAt(listed, []int{0, 2}); !errors.Is(err, lunarlight.ErrFault) || found != nil {
		t.Errorf("a place past what is listed names %v: %v", found, err)
	}
}

func TestAListIsAsLongAsItIsToBeOrAFault(t *testing.T) {
	listed := []string{"first", "last"}
	if held, err := Sized(listed, 2); err != nil || !slices.Equal(held, listed) {
		t.Errorf("a list of two is %v: %v", held, err)
	}
	for _, count := range []int{1, 3} {
		if held, err := Sized(listed, count); !errors.Is(err, lunarlight.ErrFault) || held != nil {
			t.Errorf("a list of two is taken for one of %d as %v: %v", count, held, err)
		}
	}
}

func TestAnInstantIsReadToTheNanosecondOrIsAFault(t *testing.T) {
	want := time.Date(2026, 12, 14, 9, 0, 0, 1, time.UTC)
	if read, err := Instant("2026-12-14T09:00:00.000000001Z"); err != nil || !read.Equal(want) {
		t.Errorf("an instant is read as %v: %v", read, err)
	}
	if read, err := Instant("2026-12-14"); !errors.Is(err, lunarlight.ErrFault) || !read.IsZero() {
		t.Errorf("a day is read as the instant %v: %v", read, err)
	}
}

// hosted is a question that names a host.
type hosted struct {
	Host string `json:"host"`
}

func TestAQuestionIsAnsweredAsJSON(t *testing.T) {
	refused := errors.New("refused")
	answer := func(asked hosted) (any, error) {
		if asked.Host == "none" {
			return nil, refused
		}
		return map[string]string{"ok": asked.Host}, nil
	}
	for name, ask := range map[string]func([]byte) ([]byte, error){
		"any": Answering(answer), "a port's": AnsweringPort("resolver", "addresses", answer),
	} {
		written, err := ask([]byte(`{"port":"resolver","call":"addresses","host":"a"}`))
		if err != nil || string(written) != `{"ok":"a"}` {
			t.Errorf("%s question is answered %s: %v", name, written, err)
		}
		if _, err := ask([]byte(`{"port":"resolver","call":"addresses","host":"none"}`)); err != refused {
			t.Errorf("%s question that is refused answers %v", name, err)
		}
		if _, err := ask([]byte(`{"port":"resolver","call":"addresses"}`)); !errors.Is(err, lunarlight.ErrFault) {
			t.Errorf("%s question that names no host answers %v", name, err)
		}
	}
	port := AnsweringPort("resolver", "addresses", answer)
	for _, question := range []string{
		`{"port":"http","call":"addresses","host":"a"}`, `{"port":"resolver","call":"send","host":"a"}`, `{"host":"a"}`,
	} {
		if written, err := port([]byte(question)); !errors.Is(err, lunarlight.ErrFault) || written != nil {
			t.Errorf("%s is answered %s: %v", question, written, err)
		}
	}
}

func TestAnOperationThatAsksIsReadOnceItIsDone(t *testing.T) {
	message := parsed(t)
	defer message.Close()
	request := map[string]any{"locale": "en", "arguments": map[string]any{}, "functions": []string{"own"}, "isolate": false}
	type written struct {
		Text string `json:"text"`
	}
	read, err := Run(context.Background(), "messageformat", func(f *Frame) (written, error) {
		return JSONAsking[written](f, answers("y"), "lunarlight_message_format", f.Handle(message), f.JSON(request))
	})
	if err != nil || read.Text != "y" {
		t.Fatalf("the message writes %q: %v", read.Text, err)
	}
	free(t)
}

func TestAnEngineOfAnotherReleaseIsAFault(t *testing.T) {
	if err := Start(); err != nil {
		t.Fatal(err)
	}
	carrying := func(version string) {
		engine.mu.Lock()
		defer engine.mu.Unlock()
		engine.carried["secret"] = version
	}
	carrying("another")
	t.Cleanup(func() { carrying(lunarlight.Version) })
	said(t, nothing(context.Background()), lunarlight.Fault,
		"the engine carries secret another, and this module is "+lunarlight.Version)
	if carried, err := Carries("secret"); err != nil || carried {
		t.Fatalf("a component of another release is carried: %v", err)
	}
}

func TestWhatJSONCannotWriteIsNotMarshalled(t *testing.T) {
	if written, err := Marshal(math.NaN()); err == nil || written != nil {
		t.Fatalf("a value JSON cannot write is written %s", written)
	}
}
