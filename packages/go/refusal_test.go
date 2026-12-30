package lunarlight

import (
	"errors"
	"fmt"
	"testing"
)

// own is a refusal of a package's own type, which wraps nothing.
type own struct{}

func (own) Error() string { return "own" }
func (own) Kind() string  { return "own_kind" }

func TestKindOfFindsTheFirstRefusalInTheChain(t *testing.T) {
	refused := NewError("leak", "a secret is in it", nil)
	for _, each := range []struct {
		err   error
		kind  string
		found bool
	}{
		{nil, "", false},
		{errors.New("plain"), "", false},
		{refused, "leak", true},
		{fmt.Errorf("scrubbing: %w", refused), "leak", true},
		{fmt.Errorf("outer: %w", own{}), "own_kind", true},
	} {
		if kind, found := KindOf(each.err); kind != each.kind || found != each.found {
			t.Fatalf("the kind of %v is %q, %v, and not %q, %v", each.err, kind, found, each.kind, each.found)
		}
	}
	var _ Refusal = refused
}
