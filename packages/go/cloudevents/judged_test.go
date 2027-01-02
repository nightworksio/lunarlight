package cloudevents

import (
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// answered is what the events of a batch are, as answer writes them.
func answered(answer string) ([]Judged, error) {
	var read []judgement
	if err := native.Unmarshal([]byte(answer), &read); err != nil {
		return nil, err
	}
	return judged(read)
}

func TestAnEventOfABatchIsItsPartsOrWhyItIsNone(t *testing.T) {
	events, err := answered(`[{"event":{"id":"1","source":"/s","type":"t"}},` +
		`{"refused":{"kind":"missing","message":"no id","detail":{"attribute":"id","event":1}}}]`)
	if err != nil || len(events) != 2 {
		t.Fatalf("two events are read as %v, with %v", events, err)
	}
	if events[0].Event.ID() != "1" || events[0].Refused != nil {
		t.Errorf("an event is read as %v", events[0])
	}
	if refused := events[1].Refused; refused == nil || refused.Kind() != "missing" || refused.Event != 1 {
		t.Errorf("a refusal is read as %v", refused)
	}
	for _, answer := range []string{`[{}]`, `[{"event":null,"refused":null}]`, `[{"event":{"id":"1"}}]`, `[{"refused":{"kind":"missing"}}]`} {
		if events, err := answered(answer); !errors.Is(err, lunarlight.ErrFault) || events != nil {
			t.Errorf("%s is read as %v, with %v", answer, events, err)
		}
	}
}
