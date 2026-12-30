package trace_test

import (
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/trace"
)

func TestAnUnansweredExportIsARefusalOfItsWay(t *testing.T) {
	var refusal lunarlight.Refusal = &trace.UnansweredError{Why: trace.TimedOut}
	if kind, _ := lunarlight.KindOf(refusal); kind != "timed_out" {
		t.Fatalf("an export that timed out is of kind %q", kind)
	}
}
