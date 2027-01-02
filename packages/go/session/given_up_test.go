package session_test

import (
	"context"
	"errors"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/session"
)

// A call given up is unanswered, and no refusal of the session.
func TestACallGivenUpIsNoRefusalOfASession(t *testing.T) {
	ctx, cancel := context.WithCancel(t.Context())
	cancel()
	_, errDrawn := session.Draw(ctx, make([]byte, 32))
	_, errKey := session.Key(ctx, secret.New("an-id"))
	_, errStanding := session.StandingOf(ctx, time.Unix(0, 0), time.Unix(0, 0), time.Unix(60, 0), session.Limits{})
	for name, err := range map[string]error{"a draw": errDrawn, "a key": errKey, "a standing": errStanding} {
		var refused *session.Error
		if !errors.Is(err, lunarlight.ErrUnanswered) || !errors.Is(err, context.Canceled) || errors.As(err, &refused) {
			t.Errorf("%s given up answers %v", name, err)
		}
	}
}
