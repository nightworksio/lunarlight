package cassette_test

import (
	"context"
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/cassette"
	"github.com/nightworksio/lunarlight-go/redact"
)

// A call given up, or made of what is closed, is refused as what it is, and
// answers nothing.

// unconnected is a recorder of no client.
func unconnected(t *testing.T) *cassette.Recorder {
	t.Helper()
	recorder, err := cassette.NewRecorder(t.Context(), cassette.Recording{}, nil, nil)
	if err != nil {
		t.Fatal(err)
	}
	return recorder
}

func TestARecorderOfNoClientLeavesEachRequestUnconnected(t *testing.T) {
	recorder := unconnected(t)
	defer recorder.Close()
	_, err := recorder.Send(t.Context(), signed())
	var went *cassette.UnansweredError
	if !errors.As(err, &went) || went.Kind() != "unconnected" {
		t.Fatalf("the recorder answers %v", err)
	}
}

func TestWhatIsClosedIsRefused(t *testing.T) {
	recorder := unconnected(t)
	recorded, err := recorder.Cassette(t.Context())
	if err != nil {
		t.Fatal(err)
	}
	replay, err := cassette.NewReplay(t.Context(), recorded, cassette.Rules{})
	if err != nil {
		t.Fatal(err)
	}
	replay.Close()
	recorder.Close()
	recorded.Close()
	for name, call := range map[string]func() error{
		"a recorder's send":     func() error { _, err := recorder.Send(t.Context(), signed()); return err },
		"a recorder's cassette": func() error { _, err := recorder.Cassette(t.Context()); return err },
		"the exchanges":         func() error { _, err := recorded.Exchanges(t.Context()); return err },
		"the text":              func() error { _, err := recorded.Written(t.Context()); return err },
		"a scrub":               func() error { _, err := recorded.Scrubbed(t.Context(), cassette.Scrub{}); return err },
		"a replay":              func() error { _, err := cassette.NewReplay(t.Context(), recorded, cassette.Rules{}); return err },
		"a replay's send":       func() error { _, err := replay.Send(t.Context(), signed()); return err },
		"a replay's end":        func() error { return replay.Finish(t.Context()) },
	} {
		if err := call(); !errors.Is(err, lunarlight.ErrRequest) {
			t.Errorf("%s of what is closed answers %v", name, err)
		}
	}
}

func TestACallGivenUpIsUnanswered(t *testing.T) {
	ctx, cancel := context.WithCancel(t.Context())
	cancel()
	_, errRead := cassette.Read(ctx, "{}")
	_, errMade := cassette.NewRecorder(ctx, cassette.Recording{}, nil, nil)
	for name, err := range map[string]error{"a reader": errRead, "a recorder": errMade} {
		if !errors.Is(err, lunarlight.ErrUnanswered) || !errors.Is(err, context.Canceled) {
			t.Errorf("%s given up answers %v", name, err)
		}
	}
}

func TestARecorderOfAScrubThatIsNoneIsRefused(t *testing.T) {
	scrub := cassette.Scrub{Shapes: []redact.Shape{{}}}
	if _, err := cassette.NewRecorder(t.Context(), cassette.Recording{Scrub: scrub}, nil, nil); !errors.Is(err, lunarlight.ErrRequest) {
		t.Fatalf("a shape that is none is taken: %v", err)
	}
}
