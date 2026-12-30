package webhook_test

import (
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/webhook"
)

// What a token proved is made a delivery of a token that was checked, and
// of nothing else.

func TestNoTokenProvesNothing(t *testing.T) {
	verified, err := webhook.FromIDToken(t.Context(), nil)
	var refused *webhook.RefusedError
	if verified != nil || !errors.Is(err, lunarlight.ErrRequest) || errors.As(err, &refused) {
		t.Fatalf("no token proves %v, with %v", verified, err)
	}
}
