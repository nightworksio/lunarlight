package redact_test

import (
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/redact"
	"github.com/nightworksio/lunarlight-go/secret"
)

// A spelling is made from the secret it spells, so it goes where the
// secret may, for as long as it may, and is named as it is.
func TestASpellingGoesWhereItsSecretMayForAsLongAsItMay(t *testing.T) {
	bound, err := secret.NewNamed("PIN", "a b").OnlyTo(t.Context(), "api.example.com")
	if err != nil {
		t.Fatal(err)
	}
	expires := time.Date(2027, 1, 1, 0, 0, 0, 0, time.UTC)
	held := bound.WithExpires(expires)
	plain, err := redact.Spellings(t.Context(), held)
	if err != nil {
		t.Fatal(err)
	}
	either, err := redact.SpellingsInEitherCase(t.Context(), held)
	if err != nil {
		t.Fatal(err)
	}
	all := append(append([]secret.Secret{}, plain...), either...)
	if len(all) == 0 {
		t.Fatal("a value that is not blank has spellings")
	}
	hosts, _ := held.Bound()
	for _, spelling := range all {
		if name, named := spelling.Name(); !named || name != "PIN" {
			t.Errorf("a spelling is named %q, not PIN", name)
		}
		if at, timed := spelling.Expires(); !timed || !at.Equal(expires) {
			t.Errorf("a spelling expires at %v, not %v", at, expires)
		}
		if got, tied := spelling.Bound(); !tied || !got.Equal(hosts) {
			t.Errorf("a spelling is bound to %v, not %v", got, hosts)
		}
	}
	spelled, err := redact.Spelled(t.Context(), "a b", "base64")
	if err != nil || spelled != "YSBi" {
		t.Errorf("a b spelled base64 is %q, %v", spelled, err)
	}
}
