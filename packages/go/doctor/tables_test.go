package doctor_test

import (
	"slices"
	"testing"

	"github.com/nightworksio/lunarlight-go/doctor"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
)

// The most a step's summary takes and how a check may come out are the
// crate's, as its tables.json names them.
func TestTheSummarysBoundAndTheStatusesAreTheCrates(t *testing.T) {
	tables := vectors.Tables(t, "doctor")
	most, ok := vectors.Int(tables["STEP_SUMMARY"])
	if !ok || most != doctor.StepSummary {
		t.Errorf("a step's summary takes %d bytes, and the crate's %v", doctor.StepSummary, tables["STEP_SUMMARY"])
	}
	names, ok := vectors.Texts(tables["STATUSES"])
	if !ok {
		t.Fatal("the tables hold no texts under STATUSES")
	}
	ours := []string{string(doctor.Fail), string(doctor.Warn), string(doctor.OK), string(doctor.Skip)}
	if !slices.Equal(ours, names) {
		t.Errorf("a check comes out as %v, and the crate's as %v", ours, names)
	}
}
