package webauthn_test

import (
	"context"
	"encoding/base64"
	"encoding/hex"
	"errors"
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/webauthn"
)

// Every vector of vectors/webauthn/ the engine carries, answered through
// this package as the bridge's own runner answers it. The cases of Apple's
// App Attest, Android's key attestation, and the metadata and models they
// are read from, are passed over: they are not carried.

// passedOver is the parts of the vectors that are not carried.
var passedOver = []string{"android-attest/", "app-attest/", "metadata/", "models/"}

// text is what given holds under name, as a text.
func text(given map[string]any, name string) string {
	held, _ := vectors.Text(given[name])
	return held
}

// at is the instant of the seconds since 1970 a vector writes as now.
func at(given map[string]any) time.Time {
	seconds, _ := vectors.Int(given["now"])
	return time.Unix(seconds, 0)
}

// hexed is an authenticator's extensions in hex, as the vectors write
// them, or null.
func hexed(extensions []byte) any {
	if extensions == nil {
		return nil
	}
	return hex.EncodeToString(extensions)
}

// shown is a ceremony begun, its options read as JSON, as the vectors
// compare them.
func shown(begun webauthn.Begun, err error) (any, error) {
	if err != nil {
		return nil, err
	}
	options, err := vectors.Decode([]byte(begun.Options))
	return map[string]any{"options": options, "ceremony": begun.Ceremony}, err
}

// answer is the answer this package gives given, in the shape of its
// expect.
func answer(name string, given map[string]any) (any, error) {
	kind := strings.Split(name, "/")[0]
	switch kind {
	case "record":
		return webauthn.Record(context.Background(), text(given, "record"))
	case "ceremony":
		return webauthn.Ceremony(context.Background(), text(given, "ceremony"))
	}
	party, err := webauthn.NewRelyingParty(context.Background(), text(given, "configuration"))
	if err != nil {
		return nil, err
	}
	random, _ := hex.DecodeString(text(given, "drawn"))
	switch kind {
	case "configuration":
		return true, nil
	case "registration-options":
		person := vectors.Object(given["user"])
		id, err := base64.RawURLEncoding.DecodeString(text(person, "id"))
		if err != nil {
			return nil, err
		}
		user := webauthn.User{ID: id, Name: text(person, "name"), DisplayName: text(person, "display_name")}
		excluded, _ := vectors.Texts(given["excluded"])
		return shown(party.BeginRegistration(context.Background(), user, at(given), random, excluded))
	case "authentication-options":
		allowed, _ := vectors.Texts(given["allowed"])
		return shown(party.BeginAuthentication(context.Background(), at(given), random, allowed))
	case "registration":
		done, err := party.FinishRegistration(context.Background(), text(given, "ceremony"), text(given, "response"), at(given))
		return map[string]any{"record": done.Record, "user_verified": done.UserVerified, "extensions": hexed(done.Extensions)}, err
	case "authentication":
		done, err := party.FinishAuthentication(context.Background(), text(given, "ceremony"), text(given, "response"), text(given, "record"), at(given))
		return map[string]any{
			"record": done.Record, "user_verified": done.UserVerified,
			"counter_regressed": done.CounterRegressed, "extensions": hexed(done.Extensions),
		}, err
	default:
		return nil, fmt.Errorf("%s is no kind of case of webauthn", kind)
	}
}

func TestEveryPasskeyVectorIsAnsweredAsItExpects(t *testing.T) {
	var carried []vectors.Case
	for _, one := range vectors.Read(t, "webauthn") {
		passed := false
		for _, part := range passedOver {
			passed = passed || strings.HasPrefix(one.Name, part)
		}
		if !passed {
			carried = append(carried, one)
		}
	}
	ran := vectors.AnswerEvery(t, carried, func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "webauthn", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(one.Name, given)
		var refused *webauthn.Error
		if errors.As(err, &refused) {
			return expected, map[string]any{"error": refused.Kind()}, nil
		}
		return expected, map[string]any{"ok": answered}, err
	})
	if ran <= 100 {
		t.Fatalf("vectors/webauthn holds %d passkey vectors", ran)
	}
}
