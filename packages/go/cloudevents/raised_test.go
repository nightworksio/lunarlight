package cloudevents

import (
	"encoding/json"
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

func TestARefusalNamesItsEventAndAnyOtherFailureIsAsItIs(t *testing.T) {
	said := lunarlight.NewError("missing", "no id", map[string]any{"attribute": "id", "event": json.Number("2")})
	var refused *Error
	if !errors.As(raised(said), &refused) || refused.Attribute != "id" || refused.Event != 2 || !errors.Is(refused, said) {
		t.Errorf("a refusal is answered as %v", raised(said))
	}
	for _, failed := range []error{errors.New("plain"), lunarlight.NewError(lunarlight.Unanswered, "given up", nil)} {
		if raised(failed) != failed {
			t.Errorf("%v is answered as %v", failed, raised(failed))
		}
	}
}
