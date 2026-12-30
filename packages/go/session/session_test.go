package session_test

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"testing"

	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/session"
)

func TestAnIDDrawnIsASecretKeyedByItsHash(t *testing.T) {
	drawn, err := session.Draw(context.Background(), make([]byte, 32))
	if err != nil {
		t.Fatal(err)
	}
	if drawn.ID.Expose() != strings.Repeat("A", 43) || strings.Contains(fmt.Sprint(drawn), "AAAA") {
		t.Fatalf("an id of zeros is drawn as %v", drawn)
	}
	key, err := session.Key(context.Background(), drawn.ID)
	if err != nil || key != drawn.Key {
		t.Fatalf("the id drawn is keyed as %q, not %q: %v", key, drawn.Key, err)
	}
}

func TestAFormTokenDecidesWhereTheBrowserSaysNeither(t *testing.T) {
	presented := secret.New("a-form-token")
	request := session.Request{Method: "POST", Form: &session.Form{Expected: secret.New("a-form-token"), Presented: &presented}}
	if sent, err := session.Check(context.Background(), []string{"https://notes.example"}, request); sent != session.Unsaid || err != nil {
		t.Fatalf("a request whose token is right is %q: %v", sent, err)
	}
	request.Form.Presented = nil
	_, err := session.Check(context.Background(), nil, request)
	var refused *session.Error
	if !errors.As(err, &refused) || refused.Kind() != "form_token" || refused.Error() == "" || refused.Unwrap() == nil {
		t.Fatalf("a request that carried no token back is refused with %v", err)
	}
}

func TestAHeaderSentMoreOftenIsNoneABrowserSent(t *testing.T) {
	request := session.Request{Method: "POST", Site: session.Header{"same-origin", "same-origin"}}
	if _, err := session.Check(context.Background(), []string{"https://notes.example"}, request); err == nil {
		t.Fatal("a Sec-Fetch-Site sent twice is taken")
	}
}

func TestLimitsNamedAreTheOnesASessionIsHeldTo(t *testing.T) {
	if standing, err := session.StandingOf(context.Background(), 0, 0, 60, session.Limits{Idle: 7200, Absolute: 86400}); err != nil || standing.Stands != session.Touch {
		t.Fatalf("a session a minute on stands %v: %v", standing, err)
	}
}
