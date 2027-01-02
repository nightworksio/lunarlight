package webhook

import (
	"errors"
	"net/http"
	"slices"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

func TestARefusalToSignIsTypedAndAnyOtherFailureIsNot(t *testing.T) {
	said := lunarlight.NewError("wrong_key", "the scheme signs with another", nil)
	var typed *UnsignedError
	if !errors.As(unsigned(said), &typed) || typed.Kind() != "wrong_key" || typed.Error() != said.Error() || !errors.Is(typed, said) {
		t.Errorf("a refusal to sign is answered %v", unsigned(said))
	}
	for _, failed := range []error{errors.New("plain"), lunarlight.NewError(lunarlight.Fault, "fault", nil)} {
		if unsigned(failed) != failed {
			t.Errorf("%v is answered %v", failed, unsigned(failed))
		}
	}
}

func TestTheHeadersOfARequestKeepEachOfTheirValues(t *testing.T) {
	headers := HeadersOf(http.Header{"X-Signature": {"b", "a"}, "Content-Type": {"text/plain"}})
	want := []lunarlight.Header{
		{Name: "Content-Type", Value: "text/plain"}, {Name: "X-Signature", Value: "b"}, {Name: "X-Signature", Value: "a"},
	}
	if !slices.Equal(headers, want) {
		t.Errorf("the headers are %d, and not the %d there are", len(headers), len(want))
	}
}

func TestADeliveryNamesOnlyWhatSomethingSaysOfIt(t *testing.T) {
	bare := &Verified{}
	_, named := bare.ID()
	until, timed := bare.Until()
	_, keyed := bare.Key()
	_, digested := bare.Digest()
	if named || timed || keyed || digested || !until.IsZero() {
		t.Errorf("a delivery nothing is said of names an id: %v, a time: %v, a key: %v, a digest: %v", named, timed, keyed, digested)
	}
}
