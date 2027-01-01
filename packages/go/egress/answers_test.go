package egress

import (
	"context"
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// read is what passed as answer writes it, handed one secret.
func read(answer string) (Passed, error) {
	var said passed
	if err := native.Unmarshal([]byte(answer), &said); err != nil {
		return Passed{}, err
	}
	return said.read([]secret.Secret{secret.New("x")})
}

func TestOnlyNullHoldsAConnectionToNoAddress(t *testing.T) {
	for answer, held := range map[string]bool{
		`{"host":"a.example","addresses":null}`:                false,
		`{"host":"a.example","addresses":[]}`:                  true,
		`{"url":[{"secret":0}],"addresses":["192.0.2.1"]}`:     true,
		`{"url":"wss://a.example/","addresses":["192.0.2.1"]}`: true,
	} {
		passed, err := read(answer)
		if err != nil || (passed.Addresses != nil) != held {
			t.Errorf("%s is read as %v, with %v", answer, passed.Addresses, err)
		}
	}
	for _, answer := range []string{
		`{"host":"a.example"}`, `{"host":"a.example","addresses":"192.0.2.1"}`,
		`{"host":"a.example","addresses":[null]}`, `{"addresses":["192.0.2.1"]}`,
		`{"url":null,"addresses":null}`, `{"url":[{"secret":1}],"addresses":null}`,
		`{"url":[{}],"addresses":null}`, `null`,
	} {
		if passed, err := read(answer); !errors.Is(err, lunarlight.ErrFault) {
			t.Errorf("%s is read as %v, with %v", answer, passed.Addresses, err)
		}
	}
}

func TestAListThatWasLostLetsNoHostThrough(t *testing.T) {
	var lost []string
	for name, hosts := range map[string]Hosts{"nil": OnlyTo(lost...), "empty": OnlyTo()} {
		policy, err := New(t.Context(), Policy{Hosts: hosts, Outward: InternalAllowed})
		if err != nil {
			t.Fatal(err)
		}
		_, err = policy.Dialing(t.Context(), Dial{Host: "192.0.2.1", Port: 443, TLS: true}, nil)
		var refused *RefusedError
		if !errors.As(err, &refused) {
			t.Errorf("%s hosts let a connection through: %v", name, err)
		}
	}
}

func TestTheResolverIsHandedTheContextOfTheCallThatAsks(t *testing.T) {
	type key struct{}
	ctx := context.WithValue(t.Context(), key{}, "the call's")
	policy, err := New(ctx, Policy{})
	if err != nil {
		t.Fatal(err)
	}
	defer policy.Close()
	var handed any
	resolve := func(asked context.Context, host string) ([]string, error) {
		handed = asked.Value(key{})
		return []string{"93.184.216.34"}, nil
	}
	passed, err := policy.Dialing(ctx, Dial{Host: "api.example.com", Port: 443, TLS: true}, resolve)
	if err != nil || handed != "the call's" {
		t.Fatalf("the resolver is handed %v, and the dial answers %v, %v", handed, passed, err)
	}
}
