package trace

import (
	"context"
	"encoding/json"
	"errors"
	"math"
	"reflect"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/secret"
)

// What the engine is told is written as it reads it, and what it answers is
// read back or is a fault.

func TestWhatAServiceIsDescribedByIsWrittenWhereItIsSaid(t *testing.T) {
	options := Options{
		Limits: Limits{Batch: 3, Wait: 5 * time.Second}, Scope: Scope{Name: "notes", Version: "1"}, Restarting: true,
	}
	want := map[string]any{
		"service": "api", "resource": []map[string]any{}, "restarting": true,
		"limits": map[string]any{"batch": 3, "wait_ms": int64(5000)}, "scope": map[string]any{"name": "notes", "version": "1"},
	}
	if described := options.described("api"); !reflect.DeepEqual(described, want) {
		t.Errorf("the service is described as %v, and not %v", described, want)
	}
	bare := map[string]any{"service": "api", "resource": []map[string]any{}}
	if described := (Options{}).described("api"); !reflect.DeepEqual(described, bare) {
		t.Errorf("a service of no options is described as %v", described)
	}
	unversioned := Options{Scope: Scope{Name: "notes"}}.described("api")["scope"]
	if !reflect.DeepEqual(unversioned, map[string]any{"name": "notes", "version": nil}) {
		t.Errorf("a scope of no version is described as %v", unversioned)
	}
	if most := options.Limits.batch(); most != 3 {
		t.Errorf("a batch of 3 is %d", most)
	}
	if most := (Limits{}).batch(); most != DefaultLimits().Batch {
		t.Errorf("a batch of no limit is %d", most)
	}
}

func TestAnAttributeIsWrittenByWhatItSays(t *testing.T) {
	for _, each := range []struct {
		attribute Attribute
		want      map[string]any
	}{
		{Attribute{}, map[string]any{"key": "", "text": ""}},
		{Double("a", 0.5), map[string]any{"key": "a", "double": 0.5}},
		{Double("a", math.NaN()), map[string]any{"key": "a", "double": "NaN"}},
		{Double("a", math.Inf(1)), map[string]any{"key": "a", "double": "Infinity"}},
		{Double("a", math.Inf(-1)), map[string]any{"key": "a", "double": "-Infinity"}},
		{Ints("a", 1), map[string]any{"key": "a", "ints": []int64{1}}},
	} {
		if written := each.attribute.written(); !reflect.DeepEqual(written, each.want) {
			t.Errorf("an attribute is written %v, and not %v", written, each.want)
		}
		if each.attribute.Key() != each.want["key"] {
			t.Errorf("an attribute of the key %v has the key %q", each.want["key"], each.attribute.Key())
		}
	}
}

func TestARefusalIsTypedByWhatItIsOf(t *testing.T) {
	said := lunarlight.NewError("trailing", "more after its flags", nil)
	var parent *TraceparentError
	if !errors.As(raised(said), &parent) || parent.Kind() != "trailing" || parent.Error() != "more after its flags" || !errors.Is(parent, said) {
		t.Errorf("a traceparent that is refused is answered %v", raised(said))
	}
	said = lunarlight.NewError("repeated", "a key twice", nil)
	var state *TraceStateError
	if !errors.As(raised(said), &state) || state.Kind() != "repeated" || state.Error() != "a key twice" || !errors.Is(state, said) {
		t.Errorf("a tracestate that is refused is answered %v", raised(said))
	}
	said = lunarlight.NewError("refused", "503", map[string]any{"records": json.Number("2"), "may_pass": true, "status": json.Number("503")})
	var export *ExportError
	if !errors.As(raised(said), &export) || export.Kind() != "refused" || export.Error() != "503" || !errors.Is(export, said) ||
		export.Records() != 2 || !export.MayPass() {
		t.Fatalf("an export that is refused is answered %v", raised(said))
	}
	if status, answered := export.Status(); status != 503 || !answered {
		t.Errorf("the collector answered %d, %v", status, answered)
	}
	if err := raised(lunarlight.NewError("refused", "503", map[string]any{"records": json.Number("2")})); !errors.Is(err, lunarlight.ErrFault) {
		t.Errorf("an export refused with no word of the next is answered %v", err)
	}
	for _, failed := range []error{errors.New("plain"), lunarlight.NewError(lunarlight.Fault, "fault", nil)} {
		if raised(failed) != failed {
			t.Errorf("%v is answered %v", failed, raised(failed))
		}
	}
}

func TestACollectorThatDoesNotAnswerIsSaidNotTo(t *testing.T) {
	if said := (&UnansweredError{Why: TimedOut}).Error(); said != "the collector did not answer (timed_out)" {
		t.Errorf("a collector that timed out is said as %q", said)
	}
}

// requested is the request answer writes, read with one secret handed over.
func requested(t *testing.T, answer string) (*Export, error) {
	t.Helper()
	var said request
	if err := json.Unmarshal([]byte(answer), &said); err != nil {
		t.Fatal(err)
	}
	export := &Export{}
	return export, export.read(said, []secret.Secret{secret.New("held")})
}

func TestARequestIsReadWithEachSecretItNames(t *testing.T) {
	export, err := requested(t, `{"method":"POST","url":"https://a.example","headers":[["a",[{"secret":0}]]],"most":9}`)
	if err != nil {
		t.Fatal(err)
	}
	most, limited := export.Most()
	if export.Method() != "POST" || export.URL().Expose() != "https://a.example" || most != 9 || !limited ||
		len(export.Headers()) != 1 || export.Headers()[0].Name != "a" || export.Headers()[0].Value.Expose() != "held" {
		t.Errorf("the request is %s of %d headers, of at most %d, %v", export.Method(), len(export.Headers()), most, limited)
	}
	for _, answer := range []string{
		`{"method":"POST","url":1,"headers":[]}`,
		`{"method":"POST","url":[{"secret":1}],"headers":[]}`,
		`{"method":"POST","url":[{"secret":-1}],"headers":[]}`,
		`{"method":"POST","url":[],"headers":[]}`,
		`{"method":"POST","url":"a","headers":[[1,"a"]]}`,
		`{"method":"POST","url":"a","headers":[["a",1]]}`,
	} {
		if _, err := requested(t, answer); !errors.Is(err, lunarlight.ErrFault) {
			t.Errorf("%s is read: %v", answer, err)
		}
	}
}

func TestASecretBoundToWhatIsNoHostIsNotHandedOver(t *testing.T) {
	handed := handedOver{export: &Export{}, secrets: []crossed{{value: "held", bound: &hostsOf{Hosts: []string{"no host"}}}}}
	var refused *secret.BoundError
	if export, err := handed.made(t.Context()); !errors.As(err, &refused) || export != nil {
		t.Errorf("a secret bound to what is no host is handed over in %v: %v", export, err)
	}
}

func TestAFlushStopsWhereNothingCanBeTaken(t *testing.T) {
	away := errors.New("the engine is away")
	take := func(context.Context) (*Export, error) { return nil, away }
	if taken, err := flush(t.Context(), 1, take, nil, nil); err != away || taken != 0 {
		t.Errorf("a flush that can take nothing took %d: %v", taken, err)
	}
}
