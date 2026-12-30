package webhook_test

import (
	"errors"
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/webhook"
)

// A check reads the time through the clock it is handed, which it asks
// once, and through the host's where it is handed none.

// day is how far from when a delivery was signed no scheme accepts it.
const day = 24 * time.Hour

// noKeys is a key set that holds no key.
const noKeys = `{"keys":[]}`

// stopped is a clock stopped at moment.
func stopped(moment time.Time) func() time.Time {
	return func() time.Time { return moment }
}

// counted is a clock stopped at moment, which counts in asked how often it
// is asked.
func counted(moment time.Time, asked *int) func() time.Time {
	return func() time.Time {
		*asked++
		return moment
	}
}

// signedDelivery is a delivery of Standard Webhooks signed at moment, to
// be judged by clock.
func signedDelivery(t *testing.T, moment time.Time, clock func() time.Time) webhook.Delivery {
	t.Helper()
	key := webhook.NewKey(secret.New(madeUpKey))
	body := []byte(`{"event":"order.paid"}`)
	written, err := webhook.Sign(t.Context(), webhook.Signing{Body: body, Key: key, At: moment, Vendor: "standard_webhooks", ID: "msg_1"})
	if err != nil {
		t.Fatal(err)
	}
	return webhook.Delivery{Body: body, Headers: written, Keys: []webhook.Key{key}, Clock: clock, Vendor: "standard_webhooks"}
}

// refusedFor is which time of the delivery signed at moment clock refuses.
func refusedFor(t *testing.T, moment time.Time, clock func() time.Time) webhook.Timing {
	t.Helper()
	_, err := webhook.Verify(t.Context(), signedDelivery(t, moment, clock))
	var refused *webhook.RefusedError
	if !errors.As(err, &refused) || refused.Reason != webhook.OutsideTolerance {
		t.Fatalf("a delivery outside its tolerance is %v", err)
	}
	return refused.Timing
}

func TestADeliveryIsJudgedAtTheTimeItsClockTells(t *testing.T) {
	asked := 0
	if _, err := webhook.Verify(t.Context(), signedDelivery(t, at, counted(at, &asked))); err != nil {
		t.Fatalf("a delivery judged when it was signed is %v", err)
	}
	if asked != 1 {
		t.Fatalf("the clock was asked %d times", asked)
	}
	if timing := refusedFor(t, at, stopped(at.Add(day))); timing != webhook.Expired {
		t.Fatalf("a delivery judged a day late is %q", timing)
	}
	if timing := refusedFor(t, at, stopped(at.Add(-day))); timing != webhook.IssuedAhead {
		t.Fatalf("a delivery judged a day early is %q", timing)
	}
}

func TestTheHostsClockIsReadWhereNoneIsHanded(t *testing.T) {
	if _, err := webhook.Verify(t.Context(), signedDelivery(t, time.Now(), nil)); err != nil {
		t.Fatalf("a delivery signed this second is %v", err)
	}
	if timing := refusedFor(t, time.Now().Add(-day), nil); timing != webhook.Expired {
		t.Fatalf("a delivery signed a day ago is %q", timing)
	}
	if timing := refusedFor(t, time.Now().Add(day), nil); timing != webhook.IssuedAhead {
		t.Fatalf("a delivery signed a day ahead is %q", timing)
	}
}

// askedOnce fails the test unless check, handed a clock, refuses what it
// is handed and asks the clock once.
func askedOnce(t *testing.T, name string, check func(clock func() time.Time) error) {
	t.Helper()
	asked := 0
	var refused *webhook.RefusedError
	if err := check(counted(at, &asked)); !errors.As(err, &refused) {
		t.Fatalf("%s answers %v to what is no token", name, err)
	}
	if asked != 1 {
		t.Fatalf("%s asked its clock %d times", name, asked)
	}
}

func TestEveryCheckOfATokenAsksItsClockOnce(t *testing.T) {
	token := "not.a.token"
	carried := []webhook.Header{{Name: "Authorization", Value: "Bearer " + token}}
	stated := webhook.IDTokenRules{Issuers: []string{"https://issuer.example"}, Audiences: []string{"app"}}
	askedOnce(t, "VerifyToken", func(clock func() time.Time) error {
		_, err := webhook.VerifyToken(t.Context(), webhook.PushedToken{
			Headers: carried, JWKS: []byte(noKeys), Audience: "app", Email: "it@example.com", Clock: clock,
		})
		return err
	})
	askedOnce(t, "CheckIDToken", func(clock func() time.Time) error {
		_, err := webhook.CheckIDToken(t.Context(), secret.New(token), []byte(noKeys), stated, clock)
		return err
	})
	askedOnce(t, "ScreenIDToken", func(clock func() time.Time) error {
		_, err := webhook.ScreenIDToken(t.Context(), secret.New(token), stated, clock)
		return err
	})
	askedOnce(t, "CheckBotFramework", func(clock func() time.Time) error {
		_, err := webhook.CheckBotFramework(t.Context(), webhook.Activity{
			Headers: carried, JWKS: []byte(noKeys), AppID: "app", Channel: "msteams", Clock: clock,
		})
		return err
	})
}
