package native

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
)

// layout is bindings/c/layout.json: how the library lays out what it hands
// over, in words of a pointer's bytes.
type layout struct {
	Word    int `json:"word"`
	Str     int `json:"str"`
	Buffer  int `json:"buffer"`
	Failure struct {
		Kind    int `json:"kind"`
		Message int `json:"message"`
		Detail  int `json:"detail"`
		Said    int `json:"said"`
		Size    int `json:"size"`
	} `json:"failure"`
}

func TestWhatTheLibraryHandsOverIsReadWhereItIsLaidOut(t *testing.T) {
	written, err := os.ReadFile(filepath.Join(vectors.Root(t), "bindings", "c", "layout.json"))
	if err != nil {
		t.Fatal(err)
	}
	var laid layout
	if err := json.Unmarshal(written, &laid); err != nil {
		t.Fatal(err)
	}
	for name, pair := range map[string][2]int{
		"a word":                   {word, laid.Word},
		"a LunarlightStr":          {sizeStr, laid.Str * laid.Word},
		"a LunarlightBuffer":       {sizeBuffer, laid.Buffer * laid.Word},
		"the kind of a failure":    {0, laid.Failure.Kind * laid.Word},
		"its message":              {failureMessage, laid.Failure.Message * laid.Word},
		"its detail":               {failureDetail, laid.Failure.Detail * laid.Word},
		"what it said":             {failureSaid, laid.Failure.Said * laid.Word},
		"a LunarlightFailure":      {sizeFailure, laid.Failure.Size * laid.Word},
		"the slot after a failure": {slotHandle, slotFailure + laid.Failure.Size*laid.Word},
	} {
		if pair[0] != pair[1] {
			t.Errorf("%s is at %d here and %d in the library", name, pair[0], pair[1])
		}
	}
	if slotF64%8 != 0 {
		t.Errorf("a double is written at %d, which is no multiple of eight", slotF64)
	}
}
