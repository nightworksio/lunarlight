package webauthn_test

import (
	"context"
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/webauthn"
)

// A call given up is unanswered, and no refusal of the configuration.
func TestACallGivenUpIsNoRefusalOfASetting(t *testing.T) {
	ctx, cancel := context.WithCancel(t.Context())
	cancel()
	party, err := webauthn.NewRelyingParty(ctx, configuration)
	var refused *webauthn.Error
	if !errors.Is(err, lunarlight.ErrUnanswered) || !errors.Is(err, context.Canceled) || errors.As(err, &refused) || party != nil {
		t.Fatalf("a call given up answers %v: %v", party, err)
	}
}
