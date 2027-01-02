package messageformat

import (
	"encoding/json"
	"errors"
	"math"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

// own is a formatter with a function f of the application's.
func own() *Formatter {
	return (&Formatter{locale: "en"}).WithFunction("f", FormatFunction(func(Call) (Resolved, error) { return Resolved{Text: "y"}, nil }))
}

func TestAQuestionIsAnsweredOrIsRefused(t *testing.T) {
	answered, err := own().answer([]byte(`{"call":"format","name":"f","locale":"en","operand":null,"options":{},"variable":[]}`))
	if err != nil || string(answered) != `{"ok":"y"}` {
		t.Errorf("the function answers %s: %v", answered, err)
	}
	for question, want := range map[string]error{
		`{}`: lunarlight.ErrFault,
		`{"call":"format","name":"f","locale":"en"}`:                      lunarlight.ErrFault,
		`{"call":"select","name":"f","locale":"en"}`:                      lunarlight.ErrFault,
		`{"call":"select","name":"f","locale":"en","value":null}`:         lunarlight.ErrFault,
		`{"call":"format","name":"other","locale":"en","operand":null}`:   lunarlight.ErrRequest,
		`{"call":"select","name":"other","locale":"en","keys":["a","b"]}`: lunarlight.ErrRequest,
	} {
		if answered, err := own().answer([]byte(question)); !errors.Is(err, want) || answered != nil {
			t.Errorf("%s is answered %s: %v", question, answered, err)
		}
	}
}

func TestAnAnswerJSONCannotWriteIsARequest(t *testing.T) {
	none := FormatFunction(func(Call) (Resolved, error) { return Resolved{Value: math.NaN(), Text: "y"}, nil })
	question := []byte(`{"call":"format","name":"f","locale":"en","operand":null,"options":{},"variable":[]}`)
	if answered, err := own().WithFunction("f", none).answer(question); !errors.Is(err, lunarlight.ErrRequest) || answered != nil {
		t.Errorf("a value JSON cannot write is answered %s: %v", answered, err)
	}
}

func TestAValueOfAMessageIsATextAListOrANumber(t *testing.T) {
	for _, given := range []any{"a", []string{"a"}, json.Number("1.0"), 1, 1.5, uint8(1)} {
		if _, err := value(given); err != nil {
			t.Errorf("%v is refused: %v", given, err)
		}
	}
	written, err := value(Number{text: "1.0"})
	if held, ok := written.(map[string]any); err != nil || !ok || held["number"] != "1.0" {
		t.Errorf("a number is written %v: %v", written, err)
	}
	none := struct{}{}
	if written, err := value(none); !errors.Is(err, lunarlight.ErrRequest) || written != nil {
		t.Errorf("a value that is none is written %v: %v", written, err)
	}
	for name, given := range map[string]Input{
		"a value": {Value: none}, "an option": {Value: "a", Options: map[string]Input{"b": {Value: none}}},
	} {
		if written, err := sent(given); !errors.Is(err, lunarlight.ErrRequest) || written != nil {
			t.Errorf("%s that is none is sent as %v: %v", name, written, err)
		}
	}
}

func TestAPlaceThatIsNoNumberIsTheFirst(t *testing.T) {
	if at := number(json.Number("7")); at != 7 {
		t.Errorf("the place 7 is read as %d", at)
	}
	if at := number("7"); at != 0 {
		t.Errorf("a text is read as the place %d", at)
	}
}
