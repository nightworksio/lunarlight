package problem_test

import (
	"bytes"
	"encoding/json"
	"fmt"
	"log/slog"
	"strings"
	"testing"

	"github.com/nightworksio/lunarlight-go/problem"
)

// value is a credential an application put where a problem has a text.
const value = "hunter2-not-a-real-password"

// held is a problem that holds value in each text but its code, and in its cause.
func held() problem.Problem {
	declared := problem.Declared{Code: "ACME_E0001", Status: 409, Title: value, Docs: value, Index: value}
	quoted := json.RawMessage(`"` + value + `"`)
	cause := problem.Problem{Declared: declared, What: value, Means: value, Todo: value, Detail: value}
	return problem.Problem{
		Declared: declared, What: value, Means: value, Todo: value, Detail: value, Cause: &cause,
		TodoAt: value, Remedies: []problem.Remedy{{Action: value, Place: value}, {Action: value}},
		Steps:   []problem.Step{{Name: value, Came: problem.Failed, Because: value}, {Name: value, Came: value}},
		Members: []problem.Member{{Name: "trace_id", Value: quoted}, {Name: "not a name", Value: quoted}},
	}
}

func TestNothingShowsWhatWasPutInAProblem(t *testing.T) {
	made := held()
	bare := problem.Problem{Declared: made.Declared}
	for _, one := range []struct {
		shown any
		as    string
	}{
		{made, "Problem(ACME_E0001, detail, members=[trace_id, ?])"},
		{&made, "Problem(ACME_E0001, detail, members=[trace_id, ?])"},
		{bare, "Problem(ACME_E0001)"},
		{made.Declared, "Declared(ACME_E0001)"},
		{made.Members[0], "Member(trace_id)"},
		{made.Members[1], "Member(?)"},
		{made.Remedies[0], "Remedy(place)"},
		{made.Remedies[1], "Remedy()"},
		{made.Steps[0], "Step(failed)"},
		{made.Steps[1], "Step(?)"},
		{problem.Documented{Document: made.Members[0].Value, Exit: 2}, "Documented(29 bytes, exit=2)"},
		{problem.Said{Code: "ACME_E0001", What: value, Times: 2, Said: value}, "Said(ACME_E0001, times=2)"},
	} {
		for _, verb := range []string{"%v", "%+v", "%#v", "%s", "%q", "%x", "%d"} {
			if shown := fmt.Sprintf(verb, one.shown); shown != one.as {
				t.Errorf("%s of %T is %s, and not %s", verb, one.shown, shown, one.as)
			}
		}
		if goer, ok := one.shown.(fmt.GoStringer); !ok || goer.GoString() != one.as {
			t.Errorf("GoString of %T is not %s", one.shown, one.as)
		}
		var logged bytes.Buffer
		slog.New(slog.NewTextHandler(&logged, nil)).Info("failed", "shown", one.shown)
		slog.New(slog.NewJSONHandler(&logged, nil)).Info("failed", "shown", one.shown)
		if strings.Count(logged.String(), one.as) != 2 || strings.Contains(logged.String(), value) {
			t.Errorf("a log shows %T as %s", one.shown, logged.String())
		}
	}
}

func TestWhatHoldsAProblemDoesNotShowWhatWasPutInIt(t *testing.T) {
	type job struct {
		Name    string
		Problem problem.Problem
		Members []problem.Member
		Else    []problem.Remedy
		Steps   []problem.Step
	}
	made := held()
	holder := job{Name: "ship", Problem: made, Members: made.Members, Else: made.Remedies, Steps: made.Steps}
	written, err := json.Marshal(holder)
	if err != nil {
		t.Fatal(err)
	}
	var logged bytes.Buffer
	slog.New(slog.NewTextHandler(&logged, nil)).Info("failed", "job", holder)
	slog.New(slog.NewJSONHandler(&logged, nil)).Info("failed", "job", holder)
	for _, shown := range []string{
		fmt.Sprintf("%v", holder), fmt.Sprintf("%+v", holder), fmt.Sprintf("%#v", holder),
		fmt.Sprintf("%#v", []any{made}), fmt.Errorf("the job failed: %v", made).Error(),
		string(written), logged.String(),
	} {
		if !strings.Contains(shown, "Problem(ACME_E0001") || strings.Contains(shown, value) {
			t.Errorf("shown as %s", shown)
		}
	}
}

func TestADocumentHoldsWhatAProblemDoesNotShow(t *testing.T) {
	made := held()
	made.Declared.Index, made.Cause = "https://acme.example/errors", nil
	made.Members, made.Steps = made.Members[:1], made.Steps[:1]
	documented, err := problem.Document(t.Context(), made)
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Contains(documented.Document, []byte(`"trace_id":"`+value+`"`)) {
		t.Error("the document has not the member it was given")
	}
}
