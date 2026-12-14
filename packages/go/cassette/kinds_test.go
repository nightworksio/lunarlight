package cassette

import (
	"slices"
	"testing"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
)

func TestTheWaysARequestGoesUnansweredAreTheCrates(t *testing.T) {
	failures, ok := vectors.Texts(vectors.Tables(t, "cassette")["FAILURES"])
	if !ok {
		t.Fatal("the tables hold no texts under FAILURES")
	}
	if want := append([]string{"unsendable"}, failures...); !slices.Equal(unansweredKinds, want) {
		t.Fatalf("the ways a request goes unanswered are %v, and the crate's %v", unansweredKinds, want)
	}
}
