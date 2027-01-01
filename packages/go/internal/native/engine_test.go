package native_test

import (
	"context"
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// components is every component this module has a package for.
var components = []string{
	"cassette", "cloudevents", "doctor", "egress", "hls", "http", "locale", "messageformat",
	"openid", "problem", "redact", "schedule", "secret", "session", "statement", "token", "trace", "webauthn", "webhook",
}

func TestTheEngineCarriesEveryComponentAtThisVersion(t *testing.T) {
	for _, component := range components {
		carried, err := native.Carries(component)
		if err != nil || !carried {
			t.Errorf("the engine does not carry %s %s: %v", component, lunarlight.Version, err)
		}
	}
}

func TestAComponentTheEngineIsBuiltWithoutIsAFault(t *testing.T) {
	_, err := native.Run(context.Background(), "nothing", func(*native.Frame) (struct{}, error) { return struct{}{}, nil })
	if !errors.Is(err, lunarlight.ErrFault) {
		t.Fatalf("a component that is not carried answers %v", err)
	}
}

func TestATokenIsNeitherLentNorTakenBeforeOpenIDIsLoaded(t *testing.T) {
	if native.IDToken("a token") != nil {
		t.Fatal("a token is lent before openid is loaded")
	}
	_, err := native.Run(context.Background(), "secret", func(f *native.Frame) (any, error) { return native.TakeIDToken(f) })
	if !errors.Is(err, lunarlight.ErrFault) {
		t.Fatalf("a token taken before openid is loaded answers %v", err)
	}
}

func TestAFunctionOfAnotherShapeIsAFault(t *testing.T) {
	_, err := native.Run(context.Background(), "secret", func(f *native.Frame) (struct{}, error) {
		_, err := f.Call("lunarlight_secret_new")
		return struct{}{}, err
	})
	if !errors.Is(err, lunarlight.ErrFault) {
		t.Fatalf("a call with too few parameters answers %v", err)
	}
}
