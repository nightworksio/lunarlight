package token_test

import (
	"context"
	"strings"
	"testing"

	"github.com/nightworksio/lunarlight-go/token"
)

// An address holds a name as RFC 3986 writes it: its unreserved bytes as
// they are, and any other percent-encoded, those beside them among the
// ASCII ones too.
func TestAnAddressHoldsEachByteOfANameAsAnAddressWritesIt(t *testing.T) {
	totp, err := token.FromBase32(context.Background(), shared)
	if err != nil {
		t.Fatal(err)
	}
	for name, written := range map[string]string{
		"AZaz09-._~": "AZaz09-._~",
		"@[`{/":      "%40%5B%60%7B%2F",
		" \u00e9":    "%20%C3%A9",
	} {
		address, err := totp.URI(name, "ana")
		if err != nil {
			t.Fatal(err)
		}
		if !strings.HasPrefix(address.Expose(), "otpauth://totp/"+written+":ana?") {
			t.Errorf("the issuer %q is not written %q", name, written)
		}
		if !strings.Contains(address.Expose(), "&issuer="+written+"&") {
			t.Errorf("the issuer %q is not written %q after the secret", name, written)
		}
	}
}
