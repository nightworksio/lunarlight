package webauthn_test

import (
	"context"
	"encoding/json"
	"errors"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/webauthn"
)

const configuration = `{"id":"example.org","name":"Example","origins":["https://example.org"]}`

var now = time.Date(2027, 1, 15, 8, 0, 0, 0, time.UTC)

func TestASettingThatCannotHoldIsRefusedAsItIsRead(t *testing.T) {
	_, err := webauthn.NewRelyingParty(context.Background(), `{"id":"example.org","name":"Example","origins":["https://example.org"],"algorithms":[-53]}`)
	var refused *webauthn.Error
	if !errors.As(err, &refused) || refused.Kind() != "algorithms" || refused.Error() == "" || refused.Unwrap() == nil {
		t.Fatalf("an algorithm there is not is refused with %v", err)
	}
	party, err := webauthn.NewRelyingParty(context.Background(), configuration)
	if err != nil || party.String() != "RelyingParty("+configuration+")" {
		t.Fatalf("a relying party is %v: %v", party, err)
	}
}

func TestACeremonyBegunWithNoRecordsNamesNone(t *testing.T) {
	party, err := webauthn.NewRelyingParty(context.Background(), configuration)
	if err != nil {
		t.Fatal(err)
	}
	random := make([]byte, 32)
	for at := range random {
		random[at] = byte(at)
	}
	registering, err := party.BeginRegistration(context.Background(), webauthn.User{ID: []byte("user"), Name: "ada", DisplayName: "Ada"}, now, random, nil)
	if err != nil {
		t.Fatal(err)
	}
	var options map[string]any
	if err := json.Unmarshal([]byte(registering.Options), &options); err != nil {
		t.Fatal(err)
	}
	if user, _ := options["user"].(map[string]any); user["id"] != "dXNlcg" {
		t.Fatalf("a registration is begun with %s", registering.Options)
	}
	signing, err := party.BeginAuthentication(context.Background(), now, random, nil)
	if err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal([]byte(signing.Options), &options); err != nil || options["challenge"] != "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8" {
		t.Fatalf("an authentication is begun with %s: %v", signing.Options, err)
	}
}

func TestWhatIsNotAResponseIsRefused(t *testing.T) {
	party, err := webauthn.NewRelyingParty(context.Background(), configuration)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := party.FinishRegistration(context.Background(), "{}", "{}", now); err == nil {
		t.Fatal("a registration of nothing is taken")
	}
	if _, err := party.FinishAuthentication(context.Background(), "{}", "{}", "{}", now); err == nil {
		t.Fatal("an authentication of nothing is taken")
	}
	if _, err := webauthn.Record(context.Background(), "not a record"); err == nil {
		t.Fatal("what is no record is read as one")
	}
	if _, err := party.BeginAuthentication(context.Background(), now, nil, nil); err == nil || errors.Is(err, lunarlight.ErrFault) {
		t.Fatalf("a challenge of no random bytes is refused with %v", err)
	}
}
