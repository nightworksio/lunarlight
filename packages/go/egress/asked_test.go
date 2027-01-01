package egress

import (
	"context"
	"errors"
	"slices"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// made is the policy of nothing but what ships.
func made(t *testing.T) *Egress {
	t.Helper()
	policy, err := New(t.Context(), Policy{})
	if err != nil {
		t.Fatal(err)
	}
	return policy
}

func TestARefusalIsTypedAndAnyOtherFailureIsNot(t *testing.T) {
	said, cause := lunarlight.NewError("unresolved", "no address", nil), errors.New("the resolver is away")
	var typed *RefusedError
	if !errors.As(refused(said, cause), &typed) {
		t.Fatalf("a refusal is answered as %v", refused(said, cause))
	}
	if typed.Kind() != "unresolved" || typed.Error() != "no address" || !errors.Is(typed, said) || !errors.Is(typed, cause) {
		t.Errorf("the refusal is %s, %q, of %v", typed.Kind(), typed.Error(), typed.Unwrap())
	}
	if alone := (&RefusedError{refusal: native.Refused(said)}).Unwrap(); len(alone) != 1 {
		t.Errorf("a refusal of no cause unwraps to %v", alone)
	}
	for _, failed := range []error{cause, lunarlight.NewError(lunarlight.Fault, "fault", nil)} {
		if refused(failed, nil) != failed {
			t.Errorf("%v is answered as %v", failed, refused(failed, nil))
		}
	}
}

func TestAnAddressOfOnesOwnIsAnAddress(t *testing.T) {
	if policy, err := New(t.Context(), Policy{Own: []string{"no address"}}); !errors.Is(err, lunarlight.ErrRequest) || policy != nil {
		t.Fatalf("an address that is none makes %v: %v", policy, err)
	}
}

func TestTheInternalRangesHoldTheLoopback(t *testing.T) {
	ranges, err := InternalRanges(t.Context())
	if err != nil || !slices.Contains(ranges, "127.0.0.0/8") {
		t.Fatalf("the internal ranges are %v: %v", ranges, err)
	}
}

func TestANameNobodyResolvesIsRefused(t *testing.T) {
	policy := made(t)
	defer policy.Close()
	dial := Dial{Host: "api.out-there", Port: 443, TLS: true}
	away := errors.New("the resolver is away")
	failing := func(context.Context, string) ([]string, error) { return nil, away }
	for name, resolve := range map[string]Resolver{"no resolver": nil, "one that fails": failing} {
		_, err := policy.Dialing(t.Context(), dial, resolve)
		var typed *RefusedError
		if !errors.As(err, &typed) || errors.Is(err, away) != (resolve != nil) {
			t.Errorf("a dial with %s answers %v", name, err)
		}
	}
}

func TestAURLIsReadInItsPieces(t *testing.T) {
	passed, err := read(`{"url":[{"plain":"wss://a.example/?t="},{"secret":0}],"addresses":null}`)
	if err != nil || passed.URL.Expose() != "wss://a.example/?t=x" || len(passed.URL.Secrets()) != 1 {
		t.Errorf("the URL is read as %v: %v", passed, err)
	}
}

func TestAURLThatIsNeitherATextNorPiecesIsAFault(t *testing.T) {
	for _, answer := range []string{`{"url":{"plain":"a"},"addresses":null}`, `{"url":[{"secret":1}],"addresses":null}`, `{"addresses":null}`} {
		if passed, err := read(answer); !errors.Is(err, lunarlight.ErrFault) {
			t.Errorf("%s is read as %v: %v", answer, passed, err)
		}
	}
}
