package token_test

import (
	"context"
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/token"
)

// A call given up is unanswered, and no refusal of the token.
func TestACallGivenUpIsNoRefusalOfAToken(t *testing.T) {
	ctx, cancel := context.WithCancel(t.Context())
	cancel()
	_, errDrawn := token.Random(ctx, make([]byte, 32))
	_, errHash := token.HashOf(ctx, secret.New("made-up-for-this-test"))
	for name, err := range map[string]error{"a draw": errDrawn, "a hash": errHash} {
		var refused *token.Error
		if !errors.Is(err, lunarlight.ErrUnanswered) || !errors.Is(err, context.Canceled) || errors.As(err, &refused) {
			t.Errorf("%s given up answers %v", name, err)
		}
	}
}
