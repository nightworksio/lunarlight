package webhook_test

import (
	"context"
	"errors"
	"strings"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/webhook"
)

// keeping is a store that fails to keep a delivery.
type keeping struct{}

// Insert fails.
func (keeping) Insert(context.Context, string, time.Time) (bool, error) {
	return false, errUnreachable
}

// Release forgets nothing.
func (keeping) Release(context.Context, string) error { return nil }

func TestADeliveryTheStoreCannotKeepIsRefusedWithWhatItSaid(t *testing.T) {
	verified := signedAndVerified(t, "msg_1")
	once, err := verified.Once(t.Context(), keeping{}, at.Add(time.Hour))
	var refused *webhook.RefusedError
	var said *lunarlight.Error
	if !errors.As(err, &refused) || refused.Reason != webhook.Unkept || !errors.Is(err, errUnreachable) || once != nil {
		t.Fatalf("a delivery that is not kept is %v: %v", once, err)
	}
	if !errors.As(refused.Unwrap()[0], &said) || refused.Error() != said.Error() {
		t.Errorf("the refusal says %q", refused.Error())
	}
	verified.Close()
	if once, err := verified.Once(t.Context(), keeping{}, at); !errors.Is(err, lunarlight.ErrRequest) || once != nil {
		t.Errorf("a delivery that is closed is %v: %v", once, err)
	}
}

func TestKeysThatAreNoneAreRefusedWhereTheyAreRead(t *testing.T) {
	if err := webhook.CheckJWKS(t.Context(), []byte("no keys")); err == nil {
		t.Error("keys that are none are taken")
	}
	verified, err := webhook.VerifyToken(t.Context(), webhook.PushedToken{
		Headers:  []lunarlight.Header{{Name: "authorization", Value: "Bearer no-token"}},
		Audience: "https://a.example", Email: "pusher@a.example", Issuers: []string{"https://issuer.example"}, Clock: stopped(at),
	})
	if err == nil || verified != nil {
		t.Errorf("a token checked with no keys is %v", verified)
	}
}

func TestADeliveryIsSignedWithAKeyAsItsSchemeSigns(t *testing.T) {
	if headers, err := webhook.Sign(t.Context(), webhook.Signing{}); !errors.Is(err, lunarlight.ErrRequest) || headers != nil {
		t.Errorf("a delivery is signed with no key as %v: %v", headers, err)
	}
	scheme := webhook.BodyScheme("x-signature", "sha256=", "sha256", "hex")
	signing := webhook.Signing{Body: []byte("a"), Key: webhook.NewKey(secret.New("made-up-for-this-test")), At: at, Scheme: &scheme}
	headers, err := webhook.Sign(t.Context(), signing)
	if err != nil || len(headers) != 1 || !strings.EqualFold(headers[0].Name, "x-signature") {
		t.Errorf("a delivery of a scheme of one's own is signed by %v: %v", headers, err)
	}
}
