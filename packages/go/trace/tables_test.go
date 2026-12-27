package trace_test

import (
	"encoding/json"
	"slices"
	"testing"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/trace"
)

// What is written in two languages is the same in both: the crate's
// tables.json says what each name and number is.

// numbers is the numbers of the JSON list value.
func numbers(t *testing.T, value any) []float64 {
	t.Helper()
	list, _ := value.([]any)
	read := make([]float64, 0, len(list))
	for _, item := range list {
		number, _ := item.(json.Number)
		bound, err := number.Float64()
		if err != nil {
			t.Fatalf("%v is no number", item)
		}
		read = append(read, bound)
	}
	return read
}

// whole is the whole number value.
func whole(t *testing.T, value any) int {
	t.Helper()
	read, ok := vectors.Int(value)
	if !ok {
		t.Fatalf("%v is no whole number", value)
	}
	return int(read)
}

func TestTheNamesTheBoundsAndTheLimitsAreTheCrates(t *testing.T) {
	crate := vectors.Tables(t, "trace")
	if !slices.Equal(trace.DefaultBounds(), numbers(t, crate["DEFAULT_BOUNDS"])) {
		t.Error("the default bounds are not the crate's")
	}
	if !slices.Equal(trace.SecondsBounds(), numbers(t, crate["SECONDS_BOUNDS"])) {
		t.Error("the bounds of seconds are not the crate's")
	}
	if whole(t, crate["MOST_ANSWER"]) != trace.MostAnswer || whole(t, crate["MOST_MEMBERS"]) != trace.MostMembers {
		t.Error("the most of an answer or of a tracestate is not the crate's")
	}
	for name, ours := range map[string]string{
		"OVERFLOW": trace.Overflow, "SCOPE": trace.DefaultScope, "SERVICE": trace.ServiceAttribute,
		"TRACEPARENT": trace.TraceparentHeader, "TRACESTATE": trace.TracestateHeader,
	} {
		if crate[name] != ours {
			t.Errorf("%s is %q, and the crate's %v", name, ours, crate[name])
		}
	}
	limits := vectors.Object(crate["LIMITS"])
	defaults := trace.DefaultLimits()
	if whole(t, limits["records"]) != defaults.Records || whole(t, limits["batch"]) != defaults.Batch ||
		whole(t, limits["attributes"]) != defaults.Attributes || whole(t, limits["value"]) != defaults.Value ||
		int64(whole(t, limits["wait_ms"])) != defaults.Wait.Milliseconds() || whole(t, limits["series"]) != defaults.Series ||
		whole(t, limits["bytes"]) != defaults.Bytes {
		t.Errorf("the default limits are %+v, and the crate's %v", defaults, limits)
	}
}

// ordered is the names of value, an object, by the number each holds, or
// under field of each where field is not empty.
func ordered(t *testing.T, value any, field string) []string {
	t.Helper()
	held := vectors.Object(value)
	names := make([]string, 0, len(held))
	for name := range held {
		names = append(names, name)
	}
	number := func(name string) int {
		if field == "" {
			return whole(t, held[name])
		}
		return whole(t, vectors.Object(held[name])[field])
	}
	slices.SortFunc(names, func(a, b string) int { return number(a) - number(b) })
	return names
}

// named is the names of value, an object, in order.
func named(value any) []string {
	names := make([]string, 0)
	for name := range vectors.Object(value) {
		names = append(names, name)
	}
	slices.Sort(names)
	return names
}

func TestEveryKindSeverityTemporalitySignalAndEncodingIsTheCrates(t *testing.T) {
	crate := vectors.Tables(t, "trace")
	kinds := []string{string(trace.Internal), string(trace.Server), string(trace.Client), string(trace.Producer), string(trace.Consumer)}
	if theirs := ordered(t, crate["KINDS"], ""); !slices.Equal(kinds, theirs) {
		t.Errorf("the kinds are %v, and the crate's %v", kinds, theirs)
	}
	severities := []string{
		string(trace.SeverityTrace), string(trace.SeverityDebug), string(trace.SeverityInfo),
		string(trace.SeverityWarn), string(trace.SeverityError), string(trace.SeverityFatal),
	}
	if theirs := ordered(t, crate["SEVERITIES"], "number"); !slices.Equal(severities, theirs) {
		t.Errorf("the severities are %v, and the crate's %v", severities, theirs)
	}
	temporalities := []string{string(trace.Delta), string(trace.Cumulative)}
	if theirs := ordered(t, crate["TEMPORALITIES"], ""); !slices.Equal(temporalities, theirs) {
		t.Errorf("the temporalities are %v, and the crate's %v", temporalities, theirs)
	}
	signals := []string{string(trace.Logs), string(trace.Metrics), string(trace.Traces)}
	if theirs := named(crate["SIGNALS"]); !slices.Equal(signals, theirs) {
		t.Errorf("the signals are %v, and the crate's %v", signals, theirs)
	}
	encodings := []string{string(trace.GRPC), string(trace.JSON), string(trace.Protobuf)}
	if theirs := named(crate["ENCODINGS"]); !slices.Equal(encodings, theirs) {
		t.Errorf("the encodings are %v, and the crate's %v", encodings, theirs)
	}
}
