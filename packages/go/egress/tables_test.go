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

// Whether a special-use name is refused or looked up is one setting,
// SpecialUse, and its values are the crate's, in its order, as its
// tables.json names them.
func TestTheWaysOfTakingASpecialUseNameAreTheCrates(t *testing.T) {
	names, ok := vectors.Texts(vectors.Tables(t, "egress")["SPECIAL_USE"])
	if !ok {
		t.Fatal("the tables hold no texts under SPECIAL_USE")
	}
	ours := []string{string(egress.Refused), string(egress.LookedUp)}
	if !slices.Equal(ours, names) {
		t.Fatalf("the ways of taking a special-use name are %v, and the crate's %v", ours, names)
	}
}
