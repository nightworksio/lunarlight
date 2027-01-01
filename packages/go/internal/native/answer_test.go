package native_test

import (
	"encoding/json"
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// told is an answer of every kind of member there is.
type told struct {
	Name    string          `json:"name"`
	Most    *int            `json:"most"`
	Left    string          `json:"left,omitempty"`
	Pairs   [][2]string     `json:"pairs"`
	Counts  map[string]int  `json:"counts"`
	Inner   []inner         `json:"inner"`
	Written json.RawMessage `json:"written"`
	Any     any             `json:"any"`
	// unread has no name, so no answer is held to it.
	unread string
}

// inner is an object within another.
type inner struct {
	Kind string `json:"kind"`
}

func TestAnAnswerIsReadWhole(t *testing.T) {
	whole := `{"name":"a","most":1,"pairs":[["a","b"]],"counts":{"a":1},"inner":[{"kind":"k"}],"written":null,"any":null}`
	for _, answer := range []string{
		whole,
		`{"name":"","most":null,"left":null,"pairs":[],"counts":{},"inner":[],"written":[1],"any":[null]}`,
	} {
		var read told
		if err := native.Unmarshal([]byte(answer), &read); err != nil {
			t.Errorf("%s is refused: %v", answer, err)
		}
		if read.unread != "" {
			t.Errorf("a field of no answer was read")
		}
	}
	for _, member := range []string{"name", "most", "pairs", "counts", "inner", "written", "any"} {
		var members map[string]any
		if err := json.Unmarshal([]byte(whole), &members); err != nil {
			t.Fatal(err)
		}
		delete(members, member)
		refuses[told](t, members)
	}
	for member, value := range map[string]any{
		"name": nil, "pairs": nil, "counts": nil, "inner": []any{map[string]any{}}, "most": "1", "left": 1,
	} {
		var members map[string]any
		if err := json.Unmarshal([]byte(whole), &members); err != nil {
			t.Fatal(err)
		}
		members[member] = value
		refuses[told](t, members)
	}
	refuses[[]string](t, nil)
	refuses[[]string](t, []any{nil})
	refuses[[]string](t, map[string]any{})
	refuses[map[string]int](t, nil)
	refuses[map[string]int](t, map[string]any{"a": nil})
	refuses[[][2]string](t, []any{[]string{"a"}})
	refuses[[][2]string](t, []any{[]string{"a", "b", "c"}})
	refuses[string](t, nil)
	refuses[map[string]int](t, []any{})
	refuses[told](t, []any{})
	refuses[[]byte](t, "no base64")
	refuses[[]byte](t, nil)
	refuses[[]byte](t, []any{nil})
	for _, answer := range []string{`"Ynl0ZXM="`, ` [98,121,116,101,115]`} {
		var held []byte
		if err := native.Unmarshal([]byte(answer), &held); err != nil || string(held) != "bytes" {
			t.Errorf("%s is read as %q: %v", answer, held, err)
		}
	}
}

// refuses holds Unmarshal to a fault where answer is read into a T.
func refuses[T any](t *testing.T, answer any) {
	t.Helper()
	written, err := json.Marshal(answer)
	if err != nil {
		t.Fatal(err)
	}
	var read T
	if err := native.Unmarshal(written, &read); !errors.Is(err, lunarlight.ErrFault) {
		t.Errorf("%s is read as %v, with %v", written, read, err)
	}
}
