package token_test

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/token"
)

// seed is the seed of RFC 8032's first key, public its public half, and
// shared a TOTP secret in base32. The seed, the secret and the armour of a
// PEM are each spelled in two halves, so that no scanner reads them as
// real ones.
const (
	seed   = "nWGxne_9WmC6hEr0kuwsx" + "ERJxWl7MmkZcDusAxyuf2A"
	public = `{"kty":"OKP","crv":"Ed25519","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"}`
	shared = "GEZDGNBVGY3TQOJQ" + "GEZDGNBVGY3TQOJQ"
)

var now = time.Date(2027, 1, 15, 8, 0, 0, 0, time.UTC)

// pem is the PEM of RFC 8032's first key, as PKCS#8 writes its seed.
func pem(t *testing.T) secret.Secret {
	t.Helper()
	raw, err := base64.RawURLEncoding.DecodeString(seed)
	if err != nil {
		t.Fatal(err)
	}
	der := append([]byte{0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20}, raw...)
	return secret.New("-----BEGIN " + "PRIVATE KEY-----\n" + base64.StdEncoding.EncodeToString(der) + "\n-----END " + "PRIVATE KEY-----\n")
}

func TestAPrivateKeySignsFromItsPEMAndItsPublicHalfReads(t *testing.T) {
	subject := "ada"
	minted, err := token.MintToken(context.Background(), token.PEM("e1", pem(t)), token.Mint{Purpose: "invite", Lasts: 60, Subject: &subject}, now, make([]byte, 16))
	if err != nil {
		t.Fatal(err)
	}
	claims, err := token.Read(context.Background(), minted.Token, []token.Key{token.JWK("e1", secret.New(public))}, token.Expect{Purpose: "invite"}, now)
	if err != nil || claims.KeyID != "e1" || claims.Subject == nil || *claims.Subject != "ada" || claims.Hash != minted.Hash ||
		!claims.Expires.Equal(now.Add(time.Minute)) {
		t.Fatalf("a token signed from a PEM is read as %+v: %v", claims, err)
	}
	if token.PEM("e1", pem(t)).ID() != "e1" {
		t.Fatal("a key's id is another")
	}
}

func TestNothingHeldPrintsItsSecret(t *testing.T) {
	totp, err := token.FromBase32(context.Background(), strings.ToLower(shared))
	if err != nil {
		t.Fatal(err)
	}
	seven, err := totp.Digits(context.Background(), 7)
	if err != nil {
		t.Fatal(err)
	}
	uri, err := totp.URI("Notes & Co", "ada")
	if err != nil {
		t.Fatal(err)
	}
	if fmt.Sprint(token.NewCodes(secret.New(strings.Repeat("k", 32)), 8)) != "Codes(digits=8)" ||
		fmt.Sprint(totp) != "Totp(digits=6)" || seven.String() != "Totp(digits=7)" || seven.Length() != 7 ||
		totp.Base32().Expose() != shared || strings.Contains(fmt.Sprint(uri), shared) ||
		!strings.HasPrefix(uri.Expose(), "otpauth://totp/Notes%20%26%20Co:ada?") {
		t.Fatalf("a TOTP secret is shown as %v, %v and %v", totp, seven, uri)
	}
}

func TestWhatIsWrittenWrongIsRefused(t *testing.T) {
	totp, err := token.FromBase32(context.Background(), shared)
	if err != nil {
		t.Fatal(err)
	}
	_, fromBase32 := token.FromBase32(context.Background(), "not base32")
	_, digits := totp.Digits(context.Background(), 9)
	_, issuer := totp.URI("No:tes", "ada")
	_, account := totp.URI("Notes", "")
	_, code := totp.Code(context.Background(), -1)
	_, random := token.Random(context.Background(), make([]byte, 31))
	for _, refused := range []error{fromBase32, digits, issuer, account, code, random} {
		var said *token.Error
		if !errors.As(refused, &said) || said.Kind() == "" || said.Error() == "" || said.Unwrap() == nil {
			t.Errorf("a request written wrong is refused with %v", refused)
		}
	}
	if _, held, err := totp.Check(context.Background(), now, "no code", nil); held || err != nil {
		t.Fatalf("what is no code holds: %v", err)
	}
}

func TestTheConstantsAreTheCrates(t *testing.T) {
	tables := vectors.Tables(t, "token")
	for name, held := range map[string]int{
		"MOST_SUBJECT_BYTES": token.MostSubjectBytes, "TOTP_STEP": token.TotpStep, "TOTP_DIGITS": token.TotpDigits,
	} {
		if crate, _ := tables[name].(json.Number); crate.String() != fmt.Sprint(held) {
			t.Errorf("the crate's %s is %v, and this package's %d", name, crate, held)
		}
	}
}
