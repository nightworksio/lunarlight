package http

import (
	"errors"
	"reflect"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

// What the engine answers is read whole or is a fault: a part with one end,
// and a byte that is no number, are never read as the nearest there is.

func TestWhatCameBackIsThePartOrTheWhole(t *testing.T) {
	if part, err := received([]byte(`"whole"`)); err != nil || part != nil {
		t.Errorf("the whole is read as %v: %v", part, err)
	}
	for answer, want := range map[string]ContentRange{
		`{"first":"1","last":"2","complete":"9","written":"a"}`:    {First: 1, Last: 2, HasPart: true, Complete: 9, HasComplete: true, Written: "a"},
		`{"first":"0","last":"0","complete":null,"written":"b"}`:   {HasPart: true, Written: "b"},
		`{"first":null,"last":null,"complete":"0","written":"c"}`:  {HasComplete: true, Written: "c"},
		`{"first":null,"last":null,"complete":null,"written":"d"}`: {Written: "d"},
	} {
		if part, err := received([]byte(answer)); err != nil || !reflect.DeepEqual(part, &want) {
			t.Errorf("%s is read as %+v: %v", answer, part, err)
		}
	}
	for _, answer := range []string{
		`{}`,
		`{"first":"1","last":null,"complete":"9","written":"a"}`,
		`{"first":null,"last":"2","complete":"9","written":"a"}`,
		`{"first":"1","last":"no byte","complete":"9","written":"a"}`,
		`{"first":"1","last":"2","complete":"18446744073709551616","written":"a"}`,
	} {
		if part, err := received([]byte(answer)); !errors.Is(err, lunarlight.ErrFault) || part != nil {
			t.Errorf("%s is read as %+v: %v", answer, part, err)
		}
	}
}

func TestRangesAreReadWholeOrNotAtAll(t *testing.T) {
	one := "1"
	read := rangesRead{Ranges: []boundsRead{{First: &one}, {Suffix: &one}}, Written: "bytes=1-, -1"}
	said, err := read.ranges()
	if err != nil || !reflect.DeepEqual(said, RangeRead{Ranges: []ByteRange{From(1), Suffix(1)}, Written: "bytes=1-, -1"}) {
		t.Errorf("the ranges are read as %v: %v", said, err)
	}
	read.Ranges = append(read.Ranges, boundsRead{})
	if said, err := read.ranges(); !errors.Is(err, lunarlight.ErrFault) || said.Ranges != nil {
		t.Errorf("a range that is none is read among %v: %v", said, err)
	}
}
