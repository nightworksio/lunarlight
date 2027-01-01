package cloudevents_test

import (
	"context"
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/cloudevents"
)

// A call given up is unanswered, and no refusal of the event.
func TestACallGivenUpIsNoRefusalOfAnEvent(t *testing.T) {
	event, err := cloudevents.New(t.Context(), "1", "/notes", "note.made")
	if err != nil {
		t.Fatal(err)
	}
	if event.GoString() != event.String() {
		t.Errorf("an event is shown to Go as %s, and as %s", event.GoString(), event)
	}
	ctx, cancel := context.WithCancel(t.Context())
	cancel()
	_, errNew := cloudevents.New(ctx, "1", "/notes", "note.made")
	_, errWritten := cloudevents.WriteJSON(ctx, event)
	_, errRead := cloudevents.ReadJSON(ctx, []byte("{}"), cloudevents.Limits{})
	for name, err := range map[string]error{"an event": errNew, "a message": errWritten, "a reader": errRead} {
		var refused *cloudevents.Error
		if !errors.Is(err, lunarlight.ErrUnanswered) || !errors.Is(err, context.Canceled) || errors.As(err, &refused) {
			t.Errorf("%s given up answers %v", name, err)
		}
	}
}
