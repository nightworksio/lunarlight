package cassette

import (
	"errors"
	"slices"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

func TestALeakIsTypedByItsPlaces(t *testing.T) {
	said := lunarlight.NewError("leak", "a credential is still in the cassette", map[string]any{
		"places": []any{"exchange 0, in the URL", "exchange 1, in a header"},
	})
	var leak *LeakError
	if !errors.As(leaked(said), &leak) {
		t.Fatalf("a leak is answered as %v", leaked(said))
	}
	want := []string{"exchange 0, in the URL", "exchange 1, in a header"}
	if !slices.Equal(leak.Places, want) || leak.Kind() != "leak" || leak.Error() != said.Error() || !errors.Is(leak, said) {
		t.Fatalf("a leak holds %v, %q, %q", leak.Places, leak.Kind(), leak.Error())
	}
	other := lunarlight.NewError("version", "no cassette", nil)
	if got := leaked(other); got != error(other) {
		t.Fatalf("a refusal of another kind is answered as %v", got)
	}
	plain := errors.New("plain")
	if got := leaked(plain); got != plain {
		t.Fatalf("a failure of no engine is answered as %v", got)
	}
}

func TestAStrayedReplayIsARefusal(t *testing.T) {
	var refusal lunarlight.Refusal = &StrayedError{refusal: native.Refused(lunarlight.NewError("strayed", "strayed", nil))}
	if refusal.Kind() != "strayed" {
		t.Fatalf("a strayed replay is of kind %q", refusal.Kind())
	}
}
