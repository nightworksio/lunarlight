package webhook

import (
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/secret"
)

func TestARuleThatIsStatedIsHeldToWhateverItsValue(t *testing.T) {
	plain := IDTokenRules{Issuers: []string{"https://issuer.example"}, Audiences: []string{"app"}}
	stated := plain.WithParty("").WithNonce("").WithAccessToken(secret.New("")).WithCode(secret.New("")).
		WithMaxAge(0).WithLifetime(0).WithClaim("a", "")
	secrets := []secret.Secret{}
	token := secret.New("x")
	clock := func() time.Time { return time.Unix(0, 0) }
	left := presented(token, plain, clock, &secrets)
	held := presented(token, stated, clock, &secrets)
	for _, name := range []string{"party", "nonce", "access_token", "code", "max_age", "lifetime", "claims"} {
		if _, ok := left[name]; ok {
			t.Errorf("%s is a rule nobody stated", name)
		}
		if value, ok := held[name]; !ok || value == nil {
			t.Errorf("%s is stated and left out", name)
		}
	}
	if len(stated.WithClaim("b", "").claims) != 2 || len(stated.claims) != 1 {
		t.Error("a rule added to one set of rules is added to another")
	}
}
