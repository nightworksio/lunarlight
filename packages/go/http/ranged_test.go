package http

import (
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

// A range is its first and last byte, its first alone, or how many of the
// last. Whatever else the engine names is none, and never the nearest one.
func TestOnlyTheThreeFormsOfARangeAreOne(t *testing.T) {
	one, two := "1", "2"
	for _, each := range []struct {
		first, last, suffix *string
		want                ByteRange
		held                bool
	}{
		{&one, &two, nil, Span(1, 2), true},
		{&one, &one, nil, Span(1, 1), true},
		{&two, &one, nil, ByteRange{}, false},
		{&one, nil, nil, From(1), true},
		{nil, nil, &two, Suffix(2), true},
		{nil, nil, nil, ByteRange{}, false},
		{nil, &two, nil, ByteRange{}, false},
		{nil, &two, &two, ByteRange{}, false},
		{&one, nil, &two, ByteRange{}, false},
		{&one, &two, &two, ByteRange{}, false},
	} {
		got, err := ranged(each.first, each.last, each.suffix)
		if each.held {
			if err != nil || got != each.want {
				t.Errorf("%v is not %v: %v", got, each.want, err)
			}
			continue
		}
		var said *lunarlight.Error
		if !errors.As(err, &said) || said.Kind() != lunarlight.Fault {
			t.Errorf("a range that is none was read as %v: %v", got, err)
		}
	}
}

// A byte that is no whole number of 64 bits is a fault, whichever of the
// three it is.
func TestAByteThatIsNoNumberIsNotTakenForNone(t *testing.T) {
	past, one := "18446744073709551616", "1"
	for _, each := range [][3]*string{{&past, &one, nil}, {&one, &past, nil}, {nil, nil, &past}} {
		var said *lunarlight.Error
		if got, err := ranged(each[0], each[1], each[2]); !errors.As(err, &said) || said.Kind() != lunarlight.Fault {
			t.Errorf("a byte that is no number was read as %v: %v", got, err)
		}
	}
}
