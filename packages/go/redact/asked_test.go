package redact_test

import (
	"context"
	"encoding/json"
	"errors"
	"math"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/redact"
	"github.com/nightworksio/lunarlight-go/secret"
)

// What is closed is refused, a call given up is unanswered, and neither
// answers anything.

// shipped is the redactor of the rules that ship.
func shipped(t *testing.T) *redact.Redactor {
	t.Helper()
	made, err := redact.New(t.Context())
	if err != nil {
		t.Fatal(err)
	}
	return made
}

func TestWhatIsClosedIsRefused(t *testing.T) {
	redactor := shipped(t)
	stream, err := redactor.Stream(t.Context())
	if err != nil {
		t.Fatal(err)
	}
	gate, err := redact.NewGate(t.Context(), nil)
	if err != nil {
		t.Fatal(err)
	}
	alike, err := redact.NewAlike(t.Context(), redact.StandardFresh())
	if err != nil {
		t.Fatal(err)
	}
	learned, err := redact.NewLearned(t.Context(), 8)
	if err != nil {
		t.Fatal(err)
	}
	for _, held := range []interface{ Close() }{redactor, stream, gate, alike, learned} {
		held.Close()
	}
	for name, call := range map[string]func() error{
		"a text":               func() error { _, err := redactor.Text(t.Context(), "a", nil); return err },
		"texts":                func() error { _, err := redactor.Texts(t.Context(), []string{"a"}, nil); return err },
		"what is taken":        func() error { _, err := redactor.Taken(t.Context(), "a"); return err },
		"a scan":               func() error { _, err := redactor.Scan(t.Context(), "a"); return err },
		"a value":              func() error { _, err := redactor.Value(t.Context(), "a", nil); return err },
		"what is left out":     func() error { _, err := redactor.LeftOut(t.Context()); return err },
		"a stream":             func() error { _, err := redactor.Stream(t.Context()); return err },
		"a piece":              func() error { _, err := stream.Push(t.Context(), []byte("a")); return err },
		"the rest":             func() error { _, err := stream.Finish(t.Context()); return err },
		"a report":             func() error { _, err := stream.Report(t.Context()); return err },
		"a find":               func() error { _, err := gate.Finds(t.Context(), []byte("a")); return err },
		"a check":              func() error { _, err := gate.Check(t.Context(), "a"); return err },
		"a difference":         func() error { _, err := alike.Difference(t.Context(), 1, 1); return err },
		"a margin":             func() error { _, err := learned.Margin(t.Context(), 0); return err },
		"how many are many":    func() error { _, err := learned.Many(t.Context()); return err },
		"how many are crowded": func() error { _, _, err := learned.Crowded(t.Context()); return err },
		"a learned redactor":   func() error { _, err := learned.Redactor(t.Context()); return err },
		"a learned gate":       func() error { _, err := learned.Gate(t.Context()); return err },
	} {
		if err := call(); !errors.Is(err, lunarlight.ErrRequest) {
			t.Errorf("%s of what is closed answers %v", name, err)
		}
	}
}

func TestACallGivenUpIsUnanswered(t *testing.T) {
	ctx, cancel := context.WithCancel(t.Context())
	cancel()
	for name, call := range map[string]func() error{
		"a redactor":     func() error { _, err := redact.New(ctx); return err },
		"a gate":         func() error { _, err := redact.NewGate(ctx, nil); return err },
		"a comparison":   func() error { _, err := redact.NewAlike(ctx, redact.StandardFresh()); return err },
		"what is learnt": func() error { _, err := redact.NewLearned(ctx, 8); return err },
		"the shapes":     func() error { _, err := redact.Standard(ctx); return err },
		"a spelling":     func() error { _, err := redact.Spelled(ctx, "a", "base64"); return err },
		"the spellings":  func() error { _, err := redact.Spellings(ctx, secret.New("a")); return err },
		"a reference":    func() error { _, err := redact.IsReference(ctx, "A"); return err },
		"a key":          func() error { _, err := redact.NoKeys().Holds(ctx, "a"); return err },
	} {
		if err := call(); !errors.Is(err, lunarlight.ErrUnanswered) || !errors.Is(err, context.Canceled) {
			t.Errorf("%s given up answers %v", name, err)
		}
	}
}

func TestWhatCannotBeSpelledIsRefused(t *testing.T) {
	if text, err := redact.Spelled(t.Context(), "a", "none there is"); err == nil || text != "" {
		t.Errorf("a spelling there is not writes %q", text)
	}
	// The engine reads a secret's name as text, and this is none.
	if spelled, err := redact.Spellings(t.Context(), secret.NewNamed("\xff", "a")); !errors.Is(err, lunarlight.ErrRequest) || spelled != nil {
		t.Errorf("a secret of a name that is no text is spelled %d ways: %v", len(spelled), err)
	}
}

func TestAShapeThatCannotBeMadeSaysWhich(t *testing.T) {
	_, err := redact.NewShape(t.Context(), "acme", "(", nil, "")
	var refused *redact.RuleError
	var said *lunarlight.Error
	if !errors.As(err, &refused) || refused.Kind() != redact.KindPattern || refused.Name != "acme" || refused.Reason == "" ||
		refused.Error() == "" || !errors.As(refused.Unwrap(), &said) {
		t.Fatalf("a pattern that is none is answered %v", err)
	}
	made, err := redact.NewShape(t.Context(), "acme", "acme_[a-z]{8}", nil, "")
	if err != nil || made.String() != "Shape(acme)" {
		t.Errorf("a shape is shown as %s: %v", made, err)
	}
}

func TestKeysAreWrittenAsEveryLanguageWritesThem(t *testing.T) {
	for want, keys := range map[string]redact.Keys{`[]`: redact.NoKeys(), `[{"named":["pin"]}]`: redact.NoKeys().Named("pin")} {
		if written, err := json.Marshal(keys); err != nil || string(written) != want {
			t.Errorf("the keys are written %s, and not %s: %v", written, want, err)
		}
	}
}

func TestAValueIsReadBackWithItsNumbersWhole(t *testing.T) {
	redactor := shipped(t)
	defer redactor.Close()
	report := redact.Report{}
	read, err := redactor.Value(t.Context(), map[string]any{"password": "made-up", "count": uint64(math.MaxUint64)}, report)
	held, _ := read.(map[string]any)
	if err != nil || held["password"] != redact.Marker || held["count"] != json.Number("18446744073709551615") || len(report) != 1 {
		t.Errorf("the value is read back as %v, with %v: %v", read, report, err)
	}
	if read, err := redactor.Value(t.Context(), math.NaN(), nil); err == nil || read != nil {
		t.Errorf("a value JSON cannot write is read back as %v", read)
	}
}

func TestTheFirstDifferenceIsPointedTo(t *testing.T) {
	alike, err := redact.NewAlike(t.Context(), redact.StandardFresh())
	if err != nil {
		t.Fatal(err)
	}
	defer alike.Close()
	one, other := map[string]any{"count": 1}, map[string]any{"count": 2}
	if pointers, err := alike.Difference(t.Context(), one, one); err != nil || pointers != nil {
		t.Errorf("a value differs from itself at %v: %v", pointers, err)
	}
	if pointers, err := alike.Difference(t.Context(), one, other); err != nil || len(pointers) == 0 {
		t.Errorf("two values are alike: %v, %v", pointers, err)
	}
	for _, pair := range [][2]any{{math.NaN(), one}, {one, math.NaN()}} {
		if pointers, err := alike.Difference(t.Context(), pair[0], pair[1]); err == nil || pointers != nil {
			t.Errorf("a value JSON cannot write differs at %v", pointers)
		}
	}
}

func TestTheGateOfValuesLearnedFindsThem(t *testing.T) {
	learned, err := redact.NewLearned(t.Context(), 8)
	if err != nil {
		t.Fatal(err)
	}
	defer learned.Close()
	if many, err := learned.Many(t.Context()); err != nil || many != redact.Crowded {
		t.Errorf("%d values are many: %v", many, err)
	}
	if err := learned.Keep(t.Context(), secret.New(learnedValue)); err != nil {
		t.Fatal(err)
	}
	gate, err := learned.Gate(t.Context())
	if err != nil {
		t.Fatal(err)
	}
	defer gate.Close()
	if found, err := gate.Finds(t.Context(), []byte("the token is "+learnedValue)); err != nil || !found {
		t.Errorf("a value learned is not found: %v", err)
	}
	if checked, err := gate.Check(t.Context(), "nothing"); err != nil || checked.String() != "nothing" || checked.Text() != "nothing" {
		t.Errorf("a text that holds no secret is checked as %q: %v", checked, err)
	}
}
