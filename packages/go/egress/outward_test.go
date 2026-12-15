package egress_test

import (
	"slices"
	"testing"

	"github.com/nightworksio/lunarlight-go/egress"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
)

// Where a policy may let a connection lead is one setting, Outward, and
// its values are the crate's, in its order, as its tables.json names them.
func TestThePlacesAConnectionMayLeadAreTheCrates(t *testing.T) {
	names, ok := vectors.Texts(vectors.Tables(t, "egress")["OUTWARD"])
	if !ok {
		t.Fatal("the tables hold no texts under OUTWARD")
	}
	ours := []string{string(egress.Only), string(egress.NamesUnchecked), string(egress.InternalAllowed)}
	if !slices.Equal(ours, names) {
		t.Fatalf("the places a connection may lead are %v, and the crate's %v", ours, names)
	}
}
