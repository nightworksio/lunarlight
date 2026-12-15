package secret_test

import (
	"bytes"
	"encoding/gob"
	"encoding/json"
	"encoding/xml"
	"fmt"
	"log/slog"
	"strings"
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/secret"
)

// value is what each test holds as a secret, which no printer may show.
const value = "not-a-real-key-made-for-this-test"

// holder is a type of a caller's own that holds a secret in fields of each
// kind.
type holder struct {
	Exported   secret.Secret
	unexported secret.Secret
	Text       secret.Text
	text       secret.Text
	Pointer    *secret.Secret
	List       []secret.Secret
	Map        map[string]secret.Secret
	Segment    secret.Segment
	Held       secret.Held
}

// key is a type made from a secret, as a component's key is.
type key struct {
	secret.Held
	id string
}

// printed is what every printer of Go writes of shown.
func printed(t *testing.T, shown any) []string {
	t.Helper()
	var out []string
	for _, verb := range []string{"%v", "%+v", "%#v", "%s", "%q", "%x", "%X", "%d", "%60v", "%-60s", "%.3s", "%T %v"} {
		out = append(out, fmt.Sprintf(verb, shown))
	}
	out = append(out, fmt.Sprint(shown), fmt.Sprintln(shown), fmt.Sprintf("%v", []any{shown}), fmt.Sprintf("%v", &shown))
	if written, err := json.Marshal(shown); err == nil {
		out = append(out, string(written))
	}
	if written, err := xml.Marshal(struct{ Shown any }{shown}); err == nil {
		out = append(out, string(written))
	}
	var logged bytes.Buffer
	slog.New(slog.NewJSONHandler(&logged, nil)).Info("shown", "value", shown)
	slog.New(slog.NewTextHandler(&logged, nil)).Info("shown", "value", shown)
	out = append(out, logged.String())
	return out
}

// shownOnly fails where any printer of shown writes the value.
func shownOnly(t *testing.T, name string, shown any) {
	t.Helper()
	for _, one := range printed(t, shown) {
		if strings.Contains(one, value) {
			t.Errorf("%s is printed with its value: %s", name, one)
		}
	}
}

// address is a login of an address, holding the value as its password.
func address(t *testing.T) secret.Login {
	t.Helper()
	found, ok := secret.LoginIn("postgres://app:" + value + "@db/app")
	if !ok {
		t.Fatal("an address with a login carries none")
	}
	return found
}

func TestNothingPrintsASecret(t *testing.T) {
	plain := secret.New(value)
	named := secret.NewNamed("STRIPE", value)
	text := secret.TextOf(secret.Plain("https://example.test/?key=")).AndSecret(plain).And("&x=1")
	login := address(t)
	every := map[string]any{
		"a secret":         plain,
		"a named secret":   named,
		"a text":           text,
		"a segment":        secret.Of(plain),
		"a held secret":    secret.Hold(named),
		"a key":            key{Held: secret.Hold(plain), id: "kid"},
		"a pointer to one": &plain,
		"a login":          login,
		"a login pointer":  &login,
		"a caller's type": holder{
			Exported: plain, unexported: named, Text: text, text: text, Pointer: &plain,
			List: []secret.Secret{plain}, Map: map[string]secret.Secret{"a": plain},
			Segment: secret.Of(plain), Held: secret.Hold(plain),
		},
	}
	for name, shown := range every {
		shownOnly(t, name, shown)
	}
	if plain.String() != secret.Redacted || named.String() != "[REDACTED:STRIPE]" {
		t.Fatalf("a secret is shown as %q and a named one as %q", plain, named)
	}
	if text.String() != "https://example.test/?key=[REDACTED]&x=1" {
		t.Fatalf("a text is shown as %q", text)
	}
	if fmt.Sprintf("%12v|", plain) != "  [REDACTED]|" {
		t.Fatalf("a width is not kept: %q", fmt.Sprintf("%12v|", plain))
	}
	if login.String() != "postgres://[REDACTED]@db/app" {
		t.Fatalf("a login is shown as %q", login)
	}
}

func TestNoSecretIsEncodedToBeReadBack(t *testing.T) {
	for name, held := range map[string]any{
		"a secret":  secret.New(value),
		"a text":    secret.TextOf(secret.Of(secret.New(value))),
		"a segment": secret.Of(secret.New(value)),
		"held":      secret.Hold(secret.New(value)),
		"a login":   address(t),
	} {
		var out bytes.Buffer
		if err := gob.NewEncoder(&out).Encode(held); err == nil || strings.Contains(out.String(), value) {
			t.Errorf("%s is encoded by gob", name)
		}
	}
}

func TestTheValueLeavesThroughExposeAlone(t *testing.T) {
	plain := secret.New(value)
	if plain.Expose() != value {
		t.Fatal("the value is not what was held")
	}
	if name, ok := secret.NewNamed("STRIPE", value).Name(); !ok || name != "STRIPE" {
		t.Fatal("a named secret loses its name")
	}
	if _, ok := plain.Name(); ok {
		t.Fatal("a secret with no name has one")
	}
	text := secret.TextOf(secret.Plain("a ")).AndSecret(plain)
	if text.Expose() != "a "+value || !text.HoldsSecret() || len(text.Secrets()) != 1 {
		t.Fatal("a text does not expose what it holds")
	}
	if !plain.SameAs(secret.New(value)) || plain.SameAs(secret.NewNamed("A", value)) || plain.SameAs(secret.New("other")) {
		t.Fatal("two secrets are compared otherwise than by name and value")
	}
	var zero secret.Secret
	if zero.Expose() != "" || zero.String() != secret.Redacted {
		t.Fatal("the zero secret holds something")
	}
	if secret.Hold(plain).ExposeSecret().Expose() != value {
		t.Fatal("what holds a secret does not hand it over")
	}
	login := address(t)
	if login.Scheme() != "postgres" || login.ExposeLogin() != "app:"+value || login.Rest() != "@db/app" {
		t.Fatalf("a login does not hand over its parts: %q %q", login.Scheme(), login.Rest())
	}
}

func TestTheZeroWithholderShowsTheRedaction(t *testing.T) {
	var zero secret.Withholder
	var none *secret.Withholder
	for name, withholder := range map[string]*secret.Withholder{"the zero withholder": &zero, "a nil one": none} {
		if withholder.Marker() != secret.Redacted {
			t.Fatalf("%s shows %q", name, withholder.Marker())
		}
		if got := withholder.Withheld("API_KEY=" + value); got != "API_KEY= "+secret.Redacted {
			t.Fatalf("%s withholds a setting as %q", name, got)
		}
		// A blank marker is found in every line, which is then rebuilt from
		// its words.
		if got := withholder.Withheld("error:  the   host is down"); got != "error:  the   host is down" {
			t.Fatalf("%s rewrites a line with nothing to withhold: %q", name, got)
		}
	}
}

func TestATextIsNotChangedByWhatIsAddedToIt(t *testing.T) {
	base := secret.TextOf(secret.Plain("a"))
	left := base.And("b")
	right := base.And("c")
	if left.Expose() != "ab" || right.Expose() != "ac" || base.Expose() != "a" {
		t.Fatalf("adding to a text changed another: %q %q %q", left.Expose(), right.Expose(), base.Expose())
	}
}

func TestARedactionByANameIsWhatASecretOfThatNameShows(t *testing.T) {
	if secret.Redaction("STRIPE") != secret.NewNamed("STRIPE", "x").Redacted() {
		t.Fatalf("a redaction by a name differs from the secret's")
	}
	for _, shown := range []string{secret.Redaction("STRIPE"), secret.Redaction(""), secret.Redacted} {
		if !strings.HasPrefix(shown, secret.RedactedPrefix) {
			t.Fatalf("%s does not open as every redaction does", shown)
		}
	}
}

func TestASecretExpiresAtItsInstantAndFromThenOn(t *testing.T) {
	until := time.Date(2026, 12, 14, 13, 0, 0, 0, time.UTC)
	minted := secret.NewNamed("TOKEN", "hunter2").WithExpires(until)
	if expires, ok := minted.Expires(); !ok || !expires.Equal(until) {
		t.Fatalf("the expiry is %v, %v", expires, ok)
	}
	if minted.ExpiredAt(until.Add(-time.Nanosecond)) || !minted.ExpiredAt(until) || !minted.ExpiredAt(until.Add(time.Second)) {
		t.Fatalf("a secret expires at its instant and from then on")
	}
	unlimited := secret.NewNamed("TOKEN", "hunter2")
	if _, ok := unlimited.Expires(); ok || unlimited.ExpiredAt(time.Date(9999, 1, 1, 0, 0, 0, 0, time.UTC)) {
		t.Fatalf("a secret issued for no time expired")
	}
	if minted.Redacted() != "[REDACTED:TOKEN]" || fmt.Sprint(minted) != "[REDACTED:TOKEN]" || minted.Expose() != "hunter2" {
		t.Fatalf("an expiry changed what the secret shows or holds")
	}
}

func TestSecretsAreTheSameByTheirExpiryToo(t *testing.T) {
	until := time.Date(2026, 12, 14, 13, 0, 0, 0, time.UTC)
	minted := secret.NewNamed("TOKEN", "hunter2").WithExpires(until)
	if !minted.SameAs(secret.NewNamed("TOKEN", "hunter2").WithExpires(until.In(time.FixedZone("", 3600)))) {
		t.Fatalf("one instant in two zones is one expiry")
	}
	for _, other := range []secret.Secret{
		secret.NewNamed("TOKEN", "hunter2"),
		secret.NewNamed("TOKEN", "hunter2").WithExpires(until.Add(time.Second)),
	} {
		if minted.SameAs(other) || other.SameAs(minted) {
			t.Fatalf("secrets of two expiries are the same")
		}
	}
}

func TestASecretMatchesItsValueAndNothingElseWhateverItsNameOrExpiry(t *testing.T) {
	minted := secret.NewNamed("TOKEN", "hunter2").WithExpires(time.Unix(0, 0))
	if !minted.Matches([]byte("hunter2")) {
		t.Fatal("a secret does not match its value")
	}
	for _, presented := range []string{"hunter", "hunter22", "hunter2hunter2", "Hunter2", ""} {
		if minted.Matches([]byte(presented)) {
			t.Fatalf("a secret matches %q", presented)
		}
	}
	if !secret.New("").Matches(nil) || !secret.New("Zoë").Matches([]byte("Zoë")) {
		t.Fatal("a secret does not match its value")
	}
}

func TestAStandInHoldsAValueThatIsNoCredentialAndShowsItsName(t *testing.T) {
	standIn := secret.NewStandIn("FORGE_TOKEN")
	if !standIn.SameAs(secret.NewNamed("FORGE_TOKEN", secret.StandIn)) || standIn.Expose() != secret.StandIn {
		t.Fatalf("a stand-in holds %q under its name", secret.StandIn)
	}
	if shown := standIn.String(); shown != "[REDACTED:FORGE_TOKEN]" {
		t.Fatalf("a stand-in is shown as %q", shown)
	}
	for _, character := range secret.StandIn {
		if character <= ' ' || character > '~' {
			t.Fatalf("%q is not a printable ASCII character with no white space", character)
		}
	}
}
