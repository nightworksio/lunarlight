package doctor_test

import (
	"context"
	"fmt"
	"strings"
	"testing"

	"github.com/nightworksio/lunarlight-go/doctor"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/secret"
)

// Every vector of vectors/doctor/, answered through this package as the
// bridge's own runner answers it: the report a vector writes, each secret
// of its evidence a secret.Secret, rendered the seven ways it expects.

// text is what given holds under name, as a text.
func text(given map[string]any, name string) string {
	held, _ := given[name].(string)
	return held
}

// value is the value of a piece of evidence a vector writes: a text, or
// its pieces, where a secret is `{ "secret": value, "name": name }`.
func value(given any) (*secret.Text, error) {
	switch held := given.(type) {
	case nil:
		return nil, nil
	case string:
		made := secret.TextOf(secret.Plain(held))
		return &made, nil
	case []any:
		var made secret.Text
		for _, one := range held {
			piece := vectors.Object(one)
			if plain, ok := piece["plain"].(string); ok {
				made = made.And(plain)
				continue
			}
			found, ok := piece["secret"].(string)
			if !ok {
				return nil, fmt.Errorf("%v is no piece", one)
			}
			if name, ok := piece["name"].(string); ok {
				made = made.AndSecret(secret.NewNamed(name, found))
			} else {
				made = made.AndSecret(secret.New(found))
			}
		}
		return &made, nil
	default:
		return nil, fmt.Errorf("%v is no value", given)
	}
}

// checks is the checks a vector writes.
func checks(given any) ([]doctor.Check, error) {
	listed, _ := given.([]any)
	made := make([]doctor.Check, 0, len(listed))
	for _, one := range listed {
		held := vectors.Object(one)
		check := doctor.Check{
			ID: text(held, "id"), Title: text(held, "title"), Status: doctor.Status(text(held, "status")),
			What: text(held, "what"), Means: text(held, "means"), Todo: text(held, "todo"), Said: text(held, "said"),
		}
		if place, ok := held["location"].(map[string]any); ok {
			line, _ := vectors.Int(place["line"])
			column, _ := vectors.Int(place["column"])
			check.Location = &doctor.Location{File: text(place, "file"), Line: uint32(line), Column: uint32(column)}
		}
		seen, _ := held["evidence"].([]any)
		for _, evidence := range seen {
			written := vectors.Object(evidence)
			found, err := value(written["value"])
			if err != nil {
				return nil, err
			}
			check.Evidence = append(check.Evidence, doctor.Evidence{Name: text(written, "name"), Value: found})
		}
		made = append(made, check)
	}
	return made, nil
}

// answer is the seven renderings of the report given describes, each under
// the key a vector expects it at.
func answer(given map[string]any) (any, error) {
	made, err := checks(given["checks"])
	if err != nil {
		return nil, err
	}
	report, err := doctor.NewReport(context.Background(), text(given, "name"), made, text(given, "extension"))
	if err != nil {
		return nil, err
	}
	defer report.Close()
	within := uint32(doctor.StepSummary)
	if held, ok := vectors.Int(given["within"]); ok {
		within = uint32(held)
	}
	unplaced, root := text(given, "unplaced"), text(given, "root")
	answers := map[string]any{}
	for name, rendering := range map[string]func(context.Context) (string, error){
		"annotations":  func(ctx context.Context) (string, error) { return report.Annotations(ctx, unplaced) },
		"code_quality": func(ctx context.Context) (string, error) { return report.CodeQuality(ctx, unplaced) },
		"github":       report.GitHub,
		"json":         report.JSON,
		"markdown":     func(ctx context.Context) (string, error) { return report.Markdown(ctx, within) },
		"sarif":        func(ctx context.Context) (string, error) { return report.SARIF(ctx, unplaced, root) },
		"text":         report.Text,
	} {
		if answers[name], err = rendering(context.Background()); err != nil {
			return nil, err
		}
	}
	return map[string]any{"ok": answers}, nil
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	vectors.AnswerEvery(t, vectors.Read(t, "doctor"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "doctor", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(given)
		return expected, answered, err
	})
}

func TestTheStatusAndTheExitCodeAreTheWorstFindings(t *testing.T) {
	report, err := doctor.NewReport(t.Context(), "doctor", []doctor.Check{{
		ID: "a", Title: "A", Status: doctor.Warn, What: "w", Means: "m", Todo: "t",
	}}, "")
	if err != nil {
		t.Fatal(err)
	}
	status, errStatus := report.Status(t.Context())
	code, errCode := report.ExitCode(t.Context(), 3, 4)
	if errStatus != nil || errCode != nil || status != doctor.Warn || code != 3 {
		t.Fatalf("a warning is %s and exits with %d: %v %v", status, code, errStatus, errCode)
	}
}

func TestAnApplicationsObjectIsKeptAndOneThatIsNoObjectRefused(t *testing.T) {
	report, err := doctor.NewReport(t.Context(), "doctor", nil, `{ "zone": "eu west" }`)
	if err != nil {
		t.Fatal(err)
	}
	defer report.Close()
	written, err := report.JSON(t.Context())
	if err != nil || !strings.HasSuffix(written, `,"extension":{"zone":"eu west"}}`) {
		t.Fatalf("the object is its last key: %s %v", written, err)
	}
	if _, err := doctor.NewReport(t.Context(), "doctor", nil, `{"a":1,"a":2}`); err == nil {
		t.Fatal("an object that says a key twice is refused")
	}
}
