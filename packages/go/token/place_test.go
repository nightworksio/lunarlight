package token

import (
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

func TestAPlaceNamesASecretThatWasHandedOverOrIsAFault(t *testing.T) {
	handed := []string{"first", "last"}
	for at, want := range handed {
		if got, err := (place{Secret: at}).among(handed); err != nil || got != want {
			t.Errorf("the secret at %d is not the one handed over there: %v", at, err)
		}
	}
	for _, at := range []int{-1, 2, 3} {
		var said *lunarlight.Error
		if _, err := (place{Secret: at}).among(handed); !errors.As(err, &said) || said.Kind() != lunarlight.Fault {
			t.Errorf("a place of %d among two is no fault: %v", at, err)
		}
	}
	if _, err := (place{}).among(nil); err == nil {
		t.Error("a place among no secrets is no fault")
	}
}
