package messageformat

import (
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

func TestAQuestionAFunctionCannotReadIsAFault(t *testing.T) {
	ask := func(question string) (Call, error) {
		var call asked
		if err := native.Unmarshal([]byte(question), &call); err != nil {
			return Call{}, err
		}
		return call.formatting()
	}
	call, err := ask(`{"call":"format","name":"f","locale":"en","operand":null,"options":{},"variable":[]}`)
	if err != nil || call.Operand != nil {
		t.Fatalf("a call of no operand is read as %v, with %v", call, err)
	}
	for _, question := range []string{
		`{"call":"format","name":"f","locale":"en","options":{},"variable":[]}`,
		`{"call":"format","name":"f","locale":"en","operand":{"value":"a"},"options":{},"variable":[]}`,
		`{"call":"format","name":"f","locale":"en","operand":null,"variable":[]}`,
		`{"call":"format","name":"f","locale":"en","operand":null,"options":{}}`,
		`{"call":"format","name":"f","operand":null,"options":{},"variable":[]}`,
		`{"call":"other","name":"f","locale":"en","operand":null,"options":{},"variable":[]}`,
	} {
		if call, err := ask(question); !errors.Is(err, lunarlight.ErrFault) {
			t.Errorf("%s is read as %v, with %v", question, call, err)
		}
	}
}
