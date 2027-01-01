package webhook_test

import (
	"errors"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/openid"
	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/webhook"
)

// What a token proved is made a delivery of a token that was checked, and
// of nothing else: one under the scheme openid, of the token's id and until.

func TestNoTokenProvesNothing(t *testing.T) {
	verified, err := webhook.FromIDToken(t.Context(), nil)
	var refused *webhook.RefusedError
	if verified != nil || !errors.Is(err, lunarlight.ErrRequest) || errors.As(err, &refused) {
		t.Fatalf("no token proves %v, with %v", verified, err)
	}
}

func TestATokenProvesADeliveryOfItsIDAndItsUntil(t *testing.T) {
	var given map[string]any
	for _, one := range vectors.Read(t, "openid") {
		if one.Name == "check/accepted" {
			input, _, err := vectors.Vector(vectors.WithoutSeams(one.Text), "openid", one.Name)
			if err != nil {
				t.Fatal(err)
			}
			given = input
		}
	}
	keys, err := vectors.Marshal(given["jwks"])
	if err != nil {
		t.Fatal(err)
	}
	issuers, _ := vectors.Texts(given["issuers"])
	audiences, _ := vectors.Texts(given["audiences"])
	token, err := openid.Check(t.Context(), secret.New(text(given, "token")), keys,
		openid.Rules{Issuers: issuers, Audiences: audiences}, stopped(at))
	if err != nil {
		t.Fatal(err)
	}
	verified, err := webhook.FromIDToken(t.Context(), token)
	if err != nil {
		t.Fatal(err)
	}
	defer verified.Close()
	id, named := verified.ID()
	until, timed := verified.Until()
	if verified.Scheme() != "openid" || verified.Proof() != "presented" || !named || id != token.ID() ||
		!timed || !until.Equal(token.Until()) || !until.Equal(at.Add(6*time.Minute)) {
		t.Fatalf("the token proves %s, %s, %q, %v", verified.Scheme(), verified.Proof(), id, until)
	}
	token.Close()
	if _, err := webhook.FromIDToken(t.Context(), token); !errors.Is(err, lunarlight.ErrRequest) {
		t.Fatalf("a closed token proves a delivery, with %v", err)
	}
}
