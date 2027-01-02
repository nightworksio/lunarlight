package secret

import (
	"encoding/json"
	"errors"
	"fmt"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

func TestOnlyARefusalOfWhereASecretGoesIsAMisdirectedOne(t *testing.T) {
	for _, err := range []error{errors.New("misdirected"), lunarlight.NewError(NotAHost, "misdirected", nil)} {
		if found, is := MisdirectedIn(err); is || found != nil {
			t.Errorf("%v is answered as %v", err, found)
		}
	}
	for _, one := range []struct {
		detail map[string]any
		want   Misdirected
	}{
		{
			map[string]any{"reason": "unlisted", "secret": "API_KEY", "host": "a.example"},
			Misdirected{reason: Unlisted, secret: "API_KEY", named: true, host: "a.example", hosted: true},
		},
		{map[string]any{"reason": "hostless", "secret": nil, "host": nil}, Misdirected{reason: Hostless}},
	} {
		err := fmt.Errorf("not sent: %w", lunarlight.NewError("misdirected", "said", one.detail))
		if found, is := MisdirectedIn(err); !is || *found != one.want {
			t.Errorf("the refusal of %v is answered as %v", one.detail, found)
		}
	}
}

func TestOnlyARefusalOfAnEntryIsABoundError(t *testing.T) {
	gone := errors.New("the engine is gone")
	if unlisted(gone) != gone {
		t.Fatal("an error that is not the engine's is answered as another")
	}
	unread := lunarlight.NewError(lunarlight.Request, "the request is not JSON", nil)
	if got := unlisted(unread); got != error(unread) || !errors.Is(got, lunarlight.ErrRequest) {
		t.Fatalf("a request that is not read is answered as %v", got)
	}
	detail := map[string]any{"place": json.Number("2"), "reason": "hyphen", "at": json.Number("7")}
	refused := lunarlight.NewError(NotAHost, "said", detail)
	want := BoundError{refusal: native.Refused(refused), Place: 2, Reason: HostHyphen, At: 7}
	for _, err := range []error{refused, fmt.Errorf("not bound: %w", refused)} {
		var bound *BoundError
		if !errors.As(unlisted(err), &bound) || *bound != want {
			t.Fatalf("a refusal of an entry is answered as %v", unlisted(err))
		}
		if bound.Error() != "said" || !errors.Is(bound, refused) || bound.Kind() != NotAHost {
			t.Fatalf("a refusal of an entry says %q of kind %q", bound.Error(), bound.Kind())
		}
	}
}
