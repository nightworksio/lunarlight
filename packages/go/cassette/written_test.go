package cassette

import (
	"encoding/json"
	"errors"
	"reflect"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/redact"
	"github.com/nightworksio/lunarlight-go/secret"
)

// What a recorder and a scrub are told is written for the engine, each
// secret by its place, and what the engine refuses is read back typed.

func TestAScrubNamesEachOfItsRules(t *testing.T) {
	keys := redact.NoKeys().Named("pin")
	most := uint64(64)
	var secrets []secret.Secret
	written := Scrub{
		Keys: &keys, Shapes: []redact.Shape{}, Knowing: []secret.Secret{secret.New("known")},
		Replacing:   []Replacement{{Secret: secret.New("ana"), With: "someone"}},
		Renumbering: &Renumbering{Fewest: 5, Most: 9, First: 10000},
		Keeping:     []string{"x-page"}, Showing: []string{"x-signature"}, AtMost: &most,
	}.written(&secrets)
	text, err := json.Marshal(written)
	if err != nil {
		t.Fatal(err)
	}
	const want = `{"at_most":64,"keeping":["x-page"],"knowing":[0],"renumbering":{"digits":[5,9],"first":10000},` +
		`"replacing":[[1,"someone"]],"rules":{"keys":[{"named":["pin"]}],"shapes":[]},"showing":["x-signature"]}`
	if string(text) != want {
		t.Errorf("the scrub is written %s, and not %s", text, want)
	}
	if len(secrets) != 2 || secrets[0].Expose() != "known" || secrets[1].Expose() != "ana" {
		t.Errorf("the scrub lends %d secrets", len(secrets))
	}
}

func TestABodyIsWrittenAsItsTextOrAsItsBytes(t *testing.T) {
	for want, body := range map[string][]byte{"text": []byte("é"), "base64": {0xff, 0xfe}} {
		written := form(body)
		if held, ok := written[want]; !ok || len(written) != 1 || want == "base64" && held != "//4=" || want == "text" && held != "é" {
			t.Errorf("%v is written %v", body, written)
		}
	}
}

func TestARefusalOfTheReaderIsTypedAndAnyOtherFailureIsNot(t *testing.T) {
	said := lunarlight.NewError("version", "another version", map[string]any{"meant": "lunarlight-cassette"})
	var refused *ReadError
	if !errors.As(unread(said), &refused) {
		t.Fatalf("a refusal is answered as %v", unread(said))
	}
	if refused.Kind() != "version" || refused.Error() != "another version" || refused.Meant != "lunarlight-cassette" || !errors.Is(refused, said) {
		t.Errorf("the refusal says %q, %q, %q", refused.Kind(), refused.Error(), refused.Meant)
	}
	for _, kind := range []string{lunarlight.Request, lunarlight.Unanswered, lunarlight.Fault} {
		failed := error(lunarlight.NewError(kind, "failed", nil))
		if unread(failed) != failed {
			t.Errorf("a failure of kind %s is answered as %v", kind, unread(failed))
		}
	}
}

func TestOnlyAWayARequestGoesUnansweredIsOne(t *testing.T) {
	for _, kind := range unansweredKinds {
		var went *UnansweredError
		if !errors.As(unanswered(lunarlight.NewError(kind, "went", nil)), &went) || went.Kind() != kind || went.Error() != "went" {
			t.Errorf("a request that went unanswered as %s is answered as %v", kind, went)
		}
	}
	for _, failed := range []error{errors.New("plain"), lunarlight.NewError(lunarlight.Fault, "fault", nil)} {
		if unanswered(failed) != failed {
			t.Errorf("%v is answered as %v", failed, unanswered(failed))
		}
	}
	if made := NewUnanswered("refused"); made.Error() != "the request went unanswered: refused" {
		t.Errorf("a request a client left unanswered says %q", made.Error())
	}
}

func TestAStrayedReplaySaysWhereItStrayed(t *testing.T) {
	said := lunarlight.NewError("strayed", "it strayed", map[string]any{
		"unmatched": []any{"GET https://api.example/"},
		"unused":    []any{map[string]any{"place": json.Number("1"), "request": map[string]any{}}},
	})
	var refused *StrayedError
	if !errors.As(strayed(said), &refused) {
		t.Fatalf("a replay that strayed is answered as %v", strayed(said))
	}
	if refused.Error() != "it strayed" || !errors.Is(refused, said) || !reflect.DeepEqual(refused.Unmatched, []string{"GET https://api.example/"}) ||
		len(refused.Unused) != 1 || refused.Unused[0].Place != 1 {
		t.Errorf("the replay strayed as %+v", refused)
	}
	if err := strayed(lunarlight.NewError("strayed", "it strayed", nil)); !errors.Is(err, lunarlight.ErrFault) {
		t.Errorf("a replay that does not say where it strayed is answered as %v", err)
	}
}
