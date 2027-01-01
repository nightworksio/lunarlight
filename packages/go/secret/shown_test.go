package secret_test

import (
	"context"
	"encoding"
	"errors"
	"fmt"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/secret"
)

// shownAsText is what shows itself however it is asked, and is no bytes.
type shownAsText interface {
	fmt.Stringer
	fmt.GoStringer
	encoding.TextMarshaler
	encoding.BinaryMarshaler
}

func TestEachWayToShowWhatHoldsASecretShowsItsRedaction(t *testing.T) {
	plain, named := secret.New(value), secret.NewNamed("STRIPE", value)
	for name, one := range map[string]struct {
		shown shownAsText
		want  string
	}{
		"a secret":              {plain, secret.Redacted},
		"a segment of a secret": {secret.Of(named), "[REDACTED:STRIPE]"},
		"a segment of text":     {secret.Plain("&x=1"), "&x=1"},
		"a text":                {secret.TextOf(secret.Plain("?key="), secret.Of(plain)), "?key=" + secret.Redacted},
		"what a secret made":    {secret.Hold(named), "[REDACTED:STRIPE]"},
		"a login":               {address(t), "postgres://" + secret.Redacted + "@db/app"},
	} {
		if one.shown.String() != one.want || one.shown.GoString() != one.want {
			t.Errorf("%s is shown as %q, and to Go as %q", name, one.shown.String(), one.shown.GoString())
		}
		if text, err := one.shown.MarshalText(); err != nil || string(text) != one.want {
			t.Errorf("%s is written as %q: %v", name, text, err)
		}
		if held, err := one.shown.MarshalBinary(); err == nil || held != nil {
			t.Errorf("%s is encoded as %q", name, held)
		}
	}
}

func TestWhatASecretMadeHasItsName(t *testing.T) {
	if name, ok := secret.Hold(secret.NewNamed("STRIPE", value)).Name(); !ok || name != "STRIPE" {
		t.Errorf("it is named %q, %v", name, ok)
	}
	if name, ok := secret.Hold(secret.New(value)).Name(); ok || name != "" {
		t.Errorf("what has no name is named %q", name)
	}
}

// A host the engine was not asked to read is none a secret may be sent to.
func TestAHostNobodyReadIsNeitherListedNorSentTo(t *testing.T) {
	held := apiKey(t)
	ctx, cancel := context.WithCancel(t.Context())
	cancel()
	err := held.Misdirected(ctx, apiHost, true)
	var refused *secret.Misdirected
	if !errors.Is(err, lunarlight.ErrUnanswered) || !errors.Is(err, context.Canceled) || errors.As(err, &refused) {
		t.Errorf("a host nobody read is answered %v", err)
	}
	if _, err := held.OnlyTo(ctx, apiHost); !errors.Is(err, context.Canceled) {
		t.Errorf("a list nobody read is answered %v", err)
	}
}
