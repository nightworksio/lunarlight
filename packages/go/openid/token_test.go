package openid_test

import (
	"errors"
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/openid"
	"github.com/nightworksio/lunarlight-go/secret"
)

// A token that was checked says who issued it, whom it is about, its
// claims, its id and until when it is accepted, and is shown by its issuer
// alone. Every check reads the time through the clock it is handed, which
// it asks once, and through the host's where it is handed none.

// at is when the vectors' tokens are checked.
var at = time.Date(2027, 1, 15, 8, 0, 0, 0, time.UTC)

// noKeys is a key set that holds no key.
const noKeys = `{"keys":[]}`

// vector is the input of the vector of check/ named name.
func vector(t *testing.T, name string) map[string]any {
	t.Helper()
	for _, one := range vectors.Read(t, "openid") {
		if one.Name == "check/"+name {
			given, _, err := vectors.Vector(vectors.WithoutSeams(one.Text), "openid", one.Name)
			if err != nil {
				t.Fatal(err)
			}
			return given
		}
	}
	t.Fatalf("no vector is named %s", name)
	return nil
}

// accepted is the token of the vector named name, checked at its now.
func accepted(t *testing.T, name string) *openid.IDToken {
	t.Helper()
	token, err := checked(t.Context(), vector(t, name))
	if err != nil {
		t.Fatalf("%s is refused: %v", name, err)
	}
	t.Cleanup(token.Close)
	return token
}

func TestATokenSaysWhatItIsAndUntilWhenItIsAccepted(t *testing.T) {
	token := accepted(t, "accepted")
	if token.Issuer() != "https://token.actions.example" {
		t.Errorf("it was issued by %s", token.Issuer())
	}
	if subject, ok := token.Subject(); !ok || subject != "repo:org/plugin:ref:refs/heads/main" {
		t.Errorf("it is about %q, %v", subject, ok)
	}
	if token.ID() != "openid:68a985c3cb3ca2a142ea3a724c797251ff27b6da2a383fce3fb8e57ec95b64c6" {
		t.Errorf("it is %s", token.ID())
	}
	if until := at.Add(6 * time.Minute); !token.Until().Equal(until) {
		t.Errorf("it is accepted until %v, and expires a minute before %v", token.Until(), until)
	}
	for name, said := range map[string]string{"repository": "org/plugin", "repository_id": "42", "ref_protected": "true"} {
		if claim, ok, err := token.Claim(t.Context(), name); err != nil || !ok || claim != said {
			t.Errorf("its %s is %q, %v, with %v", name, claim, ok, err)
		}
	}
	if claim, ok, err := token.Claim(t.Context(), "nonce"); err != nil || ok || claim != "" {
		t.Errorf("a claim it does not carry is %q, %v, with %v", claim, ok, err)
	}
}

func TestATokenThatExpiresPastTheLastInstantIsAcceptedUntilThen(t *testing.T) {
	token := accepted(t, "expires-past-the-year-9999")
	if token.Until().Year() != 9999 {
		t.Errorf("a token past the last instant is accepted until %v", token.Until())
	}
}

func TestABearerTokenMayNameNoSubject(t *testing.T) {
	if subject, ok := accepted(t, "jwt-without-a-subject-or-an-issue").Subject(); ok || subject != "" {
		t.Errorf("a token that names nobody is about %q", subject)
	}
}

func TestATokenIsShownByItsIssuerAlone(t *testing.T) {
	token := accepted(t, "accepted")
	for _, verb := range []string{"%v", "%+v", "%s"} {
		if shown := fmt.Sprintf(verb, token); shown != "IDToken(issuer=https://token.actions.example)" {
			t.Errorf("%s shows %s", verb, shown)
		}
	}
}

// What another package of the module hands the engine as a token is a token
// that was checked, and nothing where it is none.
func TestACheckedTokenAloneIsLentToAnotherPackagesCalls(t *testing.T) {
	if native.IDToken(accepted(t, "accepted")) == nil {
		t.Error("a checked token is not lent")
	}
	for _, none := range []any{nil, (*openid.IDToken)(nil), "a token"} {
		if native.IDToken(none) != nil {
			t.Errorf("%v is lent as a token", none)
		}
	}
}

func TestATokenThatIsClosedIsRefusedAsARequest(t *testing.T) {
	token := accepted(t, "accepted")
	token.Close()
	var refused *openid.RefusedError
	if _, _, err := token.Claim(t.Context(), "sub"); err == nil || errors.As(err, &refused) {
		t.Errorf("a claim of a closed token is %v", err)
	}
}

// counted is a clock stopped at at, which counts in asked how often it is
// asked.
func counted(asked *int) func() time.Time {
	return func() time.Time {
		*asked++
		return at
	}
}

func TestEveryCheckOfATokenAsksItsClockOnce(t *testing.T) {
	stated := openid.Rules{Issuers: []string{"https://issuer.example"}, Audiences: []string{"app"}}
	for name, check := range map[string]func(clock func() time.Time) error{
		"Check": func(clock func() time.Time) error {
			_, err := openid.Check(t.Context(), secret.New("not.a.token"), []byte(noKeys), stated, clock)
			return err
		},
		"Screen": func(clock func() time.Time) error {
			_, err := openid.Screen(t.Context(), secret.New("not.a.token"), stated, clock)
			return err
		},
	} {
		asked := 0
		var refused *openid.RefusedError
		if err := check(counted(&asked)); !errors.As(err, &refused) || refused.Reason != openid.Malformed {
			t.Fatalf("%s answers %v to what is no token", name, err)
		}
		if asked != 1 {
			t.Fatalf("%s asked its clock %d times", name, asked)
		}
	}
}

func TestTheHostsClockIsReadWhereNoneIsHanded(t *testing.T) {
	given := vector(t, "accepted")
	made := openid.Rules{Issuers: []string{"https://token.actions.example"}, Audiences: []string{"https://hooks.example"}}
	keys, err := vectors.Marshal(given["jwks"])
	if err != nil {
		t.Fatal(err)
	}
	_, err = openid.Check(t.Context(), secret.New(given["token"].(string)), keys, made, nil)
	var refused *openid.RefusedError
	if !errors.As(err, &refused) || refused.Reason != openid.OutsideTolerance {
		t.Fatalf("a token checked now is %v", err)
	}
	early := refused.Timing == openid.NotYet || refused.Timing == openid.IssuedAhead
	if time.Now().Before(at) != early {
		t.Fatalf("a token checked at %v is refused as %q", time.Now(), refused.Timing)
	}
}

func TestKeysThatAreNoneAreUnusable(t *testing.T) {
	given := vector(t, "accepted")
	made := openid.Rules{Issuers: []string{"https://token.actions.example"}, Audiences: []string{"https://hooks.example"}}
	stopped := func() time.Time { return at }
	_, err := openid.Check(t.Context(), secret.New(given["token"].(string)), nil, made, stopped)
	var refused *openid.RefusedError
	if !errors.As(err, &refused) || refused.Reason != openid.UnusableKey || !strings.Contains(err.Error(), "key") {
		t.Fatalf("a token checked with no keys is %v", err)
	}
	if !errors.Is(err, refused.Unwrap()) || refused.What != "" || refused.Timing != "" {
		t.Fatalf("a refusal of no keys says %q, %q", refused.What, refused.Timing)
	}
}

func TestARefusalNamesWhatItIsAbout(t *testing.T) {
	stated := openid.Rules{Issuers: []string{"https://issuer.example"}, Audiences: []string{"app"}}
	_, err := openid.Screen(t.Context(), secret.New("not.a.token"), stated, func() time.Time { return at })
	var refused *openid.RefusedError
	if !errors.As(err, &refused) || refused.Kind() != "malformed" || refused.What == "" {
		t.Fatalf("what is no token is refused as %v", err)
	}
}

func TestTheScreenNamesTheIssuerAndTheKey(t *testing.T) {
	for name, key := range map[string]string{"accepted": "rsa-one", "accepted-without-a-key-id": ""} {
		given := vector(t, name)
		made, err := rules(given)
		if err != nil {
			t.Fatal(err)
		}
		screened, err := openid.Screen(t.Context(), secret.New(given["token"].(string)), made, func() time.Time { return at })
		if err != nil || screened.Issuer != "https://token.actions.example" || screened.KeyID != key {
			t.Errorf("%s is screened as %+v, with %v", name, screened, err)
		}
	}
}
