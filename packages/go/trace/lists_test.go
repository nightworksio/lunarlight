package trace_test

import (
	"math"
	"reflect"
	"testing"

	"github.com/nightworksio/lunarlight-go/trace"
)

// An attribute of a list says a copy of the values it was handed, so that
// neither what a caller does to its slice after nor what it does to the one
// it reads changes what is said.
func TestAnAttributeOfAListKeepsItsOwnValues(t *testing.T) {
	texts := []string{"a", "b"}
	attribute := trace.Texts("tags", texts...)
	texts[0] = "changed"
	read, _ := attribute.Value().([]string)
	read[1] = "changed"
	if said := attribute.Value(); !reflect.DeepEqual(said, []string{"a", "b"}) {
		t.Errorf("the attribute says %v", said)
	}
	for _, each := range []struct {
		attribute trace.Attribute
		says      any
	}{
		{trace.Ints("sizes", 1, 2), []int64{1, 2}},
		{trace.Bools("flags", true, false), []bool{true, false}},
		{trace.Doubles("weights", 0.5, math.Inf(1)), []float64{0.5, math.Inf(1)}},
		// One of no values is a list all the same, and no nil.
		{trace.Texts("none"), []string{}},
		{trace.Int("size", 1), int64(1)},
	} {
		if said := each.attribute.Value(); !reflect.DeepEqual(said, each.says) {
			t.Errorf("%s says %v, and not %v", each.attribute.Key(), said, each.says)
		}
	}
}
