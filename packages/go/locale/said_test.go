package locale_test

import (
	"errors"
	"reflect"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/locale"
)

func TestARefusalSaysItsMessageByIdAndWithholdsWhatIsPrivate(t *testing.T) {
	_, err := locale.ParseTag(t.Context(), "en-$")
	var said *lunarlight.Error
	if !errors.As(err, &said) {
		t.Fatalf("a malformed tag is refused by the engine, not as %v", err)
	}
	want := map[string]any{"id": "locale.tag.malformed", "arguments": map[string]any{"subtag": nil}}
	if got := said.Said(); !reflect.DeepEqual(got, want) {
		t.Errorf("a malformed tag says %v", got)
	}
	said.Said()["id"] = "changed"
	if got := said.Said()["id"]; got != "locale.tag.malformed" {
		t.Errorf("what was said is changed by its caller, to %v", got)
	}
	if lunarlight.NewError("kind", "words", nil).Said() != nil {
		t.Error("an error said in words alone says something besides")
	}
}
