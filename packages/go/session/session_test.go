package session_test

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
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
	created, now := time.Unix(0, 0), time.Unix(60, 0)
	if standing, err := session.StandingOf(context.Background(), created, created, now, session.Limits{Idle: 7200, Absolute: 86400}); err != nil || standing.Stands != session.Touch {
		t.Fatalf("a session a minute on stands %v: %v", standing, err)
	}
}

// Each time is read to its whole second, cut down, before 1970 as well.
func TestASessionIsJudgedAtTheWholeSecondsOfItsTimes(t *testing.T) {
	created := time.Unix(-10, 999_999_999)
	for _, each := range []struct {
		now  time.Time
		left uint64
	}{{time.Unix(-1, 999_999_999), 91}, {time.Unix(0, 0), 90}} {
		standing, err := session.StandingOf(t.Context(), created, created, each.now, session.Limits{Absolute: 100})
		if err != nil || standing.Left != each.left {
			t.Errorf("at %v there are %d seconds left, and not %d: %v", each.now, standing.Left, each.left, err)
		}
	}
}

func TestATimePastTheLastThereIsIsRefused(t *testing.T) {
	now, past := time.Unix(0, 0), time.Date(10_000, 1, 1, 0, 0, 0, 0, time.UTC)
	for name, times := range map[string][3]time.Time{
		"signed in to": {past, now, now}, "last used": {now, past, now}, "judged": {now, now, past},
	} {
		if _, err := session.StandingOf(t.Context(), times[0], times[1], times[2], session.Limits{}); !errors.Is(err, lunarlight.ErrRequest) {
			t.Errorf("a session %s past the year 9999 is answered %v", name, err)
		}
	}
}
