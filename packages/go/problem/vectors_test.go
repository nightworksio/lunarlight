package problem_test

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/problem"
)

// Every vector of vectors/problem/, answered through this package as the
// bridge's own runner answers it: document/ hands over the problem, and
// answers its document as the exact text too, a member of it handed over
// as the text the vector writes, folded/ the list of them, declared/ the
// declaration and retry/ the retry, each written as this package's types.
// The package takes texts and says no message, so told/ is marked as the
// bridge's to pass over, and [vectors.Shared] does not read it.

// text is what given holds under name, as a text.
func text(given map[string]any, name string) string {
	held, _ := given[name].(string)
	return held
}

// whole is what given holds under name, as a whole number, and whether it
// holds one.
func whole(given map[string]any, name string) (int64, bool) {
	return vectors.Int(given[name])
}

// declared is the declaration a vector writes.
func declared(given map[string]any) problem.Declared {
	status, _ := whole(given, "status")
	made := problem.Declared{
		Code: text(given, "code"), Status: uint16(status), Title: text(given, "title"), Docs: text(given, "docs"),
		Index: text(given, "index"), Severity: problem.Severity(text(given, "severity")),
		Means: text(given, "means"),
	}
	if exit, ok := whole(given, "exit"); ok {
		code := uint8(exit)
		made.Exit = &code
	}
	return made
}

// written is the problem a vector writes.
func written(given map[string]any) problem.Problem {
	made := problem.Problem{
		Declared: declared(vectors.Object(given["declared"])),
		What:     text(given, "what"), Means: text(given, "means"), Todo: text(given, "todo"),
		Detail: text(given, "detail"),
		State:  problem.State(text(given, "state")), TodoAt: text(given, "todo_at"),
	}
	made.MarkingDetail, _ = given["marking_detail"].(bool)
	remedies, _ := given["remedies"].([]any)
	for _, one := range remedies {
		remedy := vectors.Object(one)
		made.Remedies = append(made.Remedies, problem.Remedy{Action: text(remedy, "action"), Place: text(remedy, "place")})
	}
	steps, _ := given["steps"].([]any)
	for _, one := range steps {
		step := vectors.Object(one)
		lasting, _ := step["lasting"].(bool)
		made.Steps = append(made.Steps, problem.Step{
			Name: text(step, "name"), Came: problem.Came(text(step, "came")),
			Because: text(step, "because"), Lasting: lasting,
		})
	}
	if millis, ok := whole(given, "retry_after_ms"); ok {
		wait := time.Duration(millis) * time.Millisecond
		made.RetryAfter = &wait
	}
	if cause, ok := given["cause"].(map[string]any); ok {
		held := written(cause)
		made.Cause = &held
	}
	members, _ := given["members"].([]any)
	for _, one := range members {
		pair, _ := one.([]any)
		if len(pair) != 2 {
			continue
		}
		name, _ := pair[0].(string)
		value, _ := pair[1].(string)
		made.Members = append(made.Members, problem.Member{Name: name, Value: json.RawMessage(value)})
	}
	return made
}

// retried is what the retry a vector writes comes to.
func retried(given map[string]any) (any, error) {
	tries := vectors.Object(given["retry"])
	attempts, _ := whole(tries, "attempts")
	retry := problem.Retry{Attempts: uint32(attempts)}
	if backoff, ok := tries["backoff"].(map[string]any); ok {
		first, _ := whole(backoff, "first_ms")
		longest, _ := whole(backoff, "longest_ms")
		jitter, _ := backoff["jitter"].(bool)
		retry.Backoff = &problem.Backoff{
			First: time.Duration(first) * time.Millisecond, Longest: time.Duration(longest) * time.Millisecond, Jitter: jitter,
		}
	}
	attempt, _ := whole(given, "attempt")
	var draw *uint64
	if drawn, ok := whole(given, "draw"); ok {
		held := uint64(drawn)
		draw = &held
	}
	wait, err := retry.After(context.Background(), uint32(attempt), draw)
	if err != nil {
		return nil, err
	}
	answer := map[string]any{"wait_ms": nil, "said": nil}
	if wait.Again {
		answer["wait_ms"] = wait.Millis
	}
	if wait.Said != "" {
		answer["said"] = wait.Said
	}
	return answer, nil
}

// answer is what this package answers for the vector of name.
func answer(name string, given map[string]any) (any, error) {
	kind, _, _ := strings.Cut(name, "/")
	switch kind {
	case "document":
		documented, err := problem.Document(context.Background(), written(vectors.Object(given["problem"])))
		if err != nil {
			return nil, err
		}
		document, err := vectors.Decode(documented.Document)
		return map[string]any{"document": document, "text": string(documented.Document), "exit": documented.Exit}, err
	case "folded":
		listed, _ := given["problems"].([]any)
		problems := make([]problem.Problem, 0, len(listed))
		for _, one := range listed {
			problems = append(problems, written(vectors.Object(one)))
		}
		said, err := problem.Folded(context.Background(), problems)
		answers := make([]any, 0, len(said))
		for _, one := range said {
			var words any
			if one.Said != "" {
				words = one.Said
			}
			answers = append(answers, map[string]any{"code": one.Code, "what": one.What, "times": one.Times, "said": words})
		}
		return answers, err
	case "declared":
		return problem.Explained(context.Background(), declared(given))
	case "retry":
		return retried(given)
	default:
		return nil, fmt.Errorf("%s is no kind of case problem answers", name)
	}
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	vectors.AnswerEvery(t, vectors.Shared(t, "problem"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "problem", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(one.Name, given)
		var said *lunarlight.Error
		if errors.As(err, &said) && !errors.Is(err, lunarlight.ErrFault) {
			return expected, map[string]any{"error": said.Kind()}, nil
		}
		return expected, map[string]any{"ok": answered}, err
	})
}
