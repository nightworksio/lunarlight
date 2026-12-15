package secret_test

import (
	"fmt"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/secret"
)

// Every vector of vectors/secret/, whose shapes are written at the head of
// the crate's tests/vectors.rs, and the constants of its tables.json. A
// case's kind is told by its first directory.

// worded is a withholder of a marker of words, as the crate's runner
// writes one.
var worded, _ = secret.NewWithholder("(set, not shown)")

// fields is the values of given under names, refusing a key the runner
// does not know, as the crate's runner refuses one.
func fields(given map[string]any, names ...string) ([]any, error) {
	for key := range given {
		if !slices.Contains(names, key) {
			return nil, fmt.Errorf("does not know how to answer %q", key)
		}
	}
	values := make([]any, len(names))
	for at, name := range names {
		values[at] = given[name]
	}
	return values, nil
}

// answered is every answer a vector of withheld/ holds for line.
func answered(line string) map[string]any {
	var login any
	if found, ok := secret.LoginIn(line); ok {
		login = []string{found.Scheme(), found.ExposeLogin(), found.Rest()}
	}
	_, marker := secret.NewWithholder(line)
	return map[string]any{
		"withheld":    secret.Withheld(line),
		"text":        secret.WithheldText(line),
		"query":       secret.WithoutQuery(line),
		"credentials": secret.WithoutCredentials(line),
		"none":        secret.WithheldBy(line, func(string) bool { return false }),
		"all":         secret.WithheldBy(line, func(string) bool { return true }),
		"secret":      secret.IsSecret(line),
		"login":       login,
		"worded":      worded.WithheldText(line),
		"marker":      marker,
	}
}

// takenOut is the text of a vector of without-secrets/ with its secrets
// taken out.
func takenOut(given map[string]any) (string, error) {
	values, err := fields(given, "text", "secrets", "named")
	if err != nil {
		return "", err
	}
	text, _ := values[0].(string)
	listed, _ := values[1].([]any)
	named, ok := values[2].(bool)
	if !ok {
		return "", fmt.Errorf("named is no flag")
	}
	var known []secret.Secret
	for _, one := range listed {
		held, err := fields(vectors.Object(one), "value", "name")
		if err != nil {
			return "", err
		}
		value, _ := held[0].(string)
		if name, ok := held[1].(string); ok {
			known = append(known, secret.NewNamed(name, value))
		} else {
			known = append(known, secret.New(value))
		}
	}
	return secret.WithoutSecrets(text, known, func(held secret.Secret) string {
		if named {
			return held.Redacted()
		}
		return secret.Redacted
	}), nil
}

// redaction is the redaction a vector of redaction/ asks for: of its name,
// or of none where that is null.
func redaction(given map[string]any) (string, error) {
	values, err := fields(given, "redaction")
	if err != nil {
		return "", err
	}
	if values[0] == nil {
		return secret.Redacted, nil
	}
	name, ok := values[0].(string)
	if !ok {
		return "", fmt.Errorf("redaction is no name")
	}
	return secret.Redaction(name), nil
}

// expired answers whether a secret issued until the input's expires, or for
// no time where that is null, has expired at its at.
func expired(given map[string]any) (map[string]any, error) {
	values, err := fields(given, "expires", "at")
	if err != nil {
		return nil, err
	}
	held := secret.NewNamed("TOKEN", "hunter2")
	if values[0] != nil {
		text, _ := values[0].(string)
		expires, err := time.Parse(time.RFC3339Nano, text)
		if err != nil {
			return nil, err
		}
		held = held.WithExpires(expires)
	}
	text, _ := values[1].(string)
	at, err := time.Parse(time.RFC3339Nano, text)
	if err != nil {
		return nil, err
	}
	return map[string]any{"expired": held.ExpiredAt(at)}, nil
}

// answer is what this package answers for the input of name.
func answer(name string, given map[string]any) (any, error) {
	kind, _, _ := strings.Cut(name, "/")
	switch kind {
	case "setting":
		values, err := fields(given, "name")
		if err != nil {
			return nil, err
		}
		setting, _ := values[0].(string)
		return map[string]any{"ok": map[string]any{"secret": secret.IsSecret(setting)}}, nil
	case "withheld":
		values, err := fields(given, "lines")
		if err != nil {
			return nil, err
		}
		lines, ok := vectors.Texts(values[0])
		if !ok {
			return nil, fmt.Errorf("lines are no texts")
		}
		answers := make([]any, 0, len(lines))
		for _, line := range lines {
			answers = append(answers, answered(line))
		}
		return map[string]any{"ok": answers}, nil
	case "excerpt":
		values, err := fields(given, "said", "most")
		if err != nil {
			return nil, err
		}
		said, _ := values[0].(string)
		most, ok := vectors.Int(values[1])
		if !ok || most < 0 {
			return nil, fmt.Errorf("most is no count")
		}
		return map[string]any{"ok": secret.Excerpt(said, uint(most))}, nil
	case "without-secrets":
		text, err := takenOut(given)
		if err != nil {
			return nil, err
		}
		return map[string]any{"ok": text}, nil
	case "redaction":
		text, err := redaction(given)
		if err != nil {
			return nil, err
		}
		return map[string]any{"ok": text}, nil
	case "expired":
		got, err := expired(given)
		if err != nil {
			return nil, err
		}
		return map[string]any{"ok": got}, nil
	default:
		return nil, fmt.Errorf("%s: no such kind of case", name)
	}
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	ran := vectors.AnswerEvery(t, vectors.Read(t, "secret"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "secret", one.Name)
		if err != nil {
			return nil, nil, err
		}
		got, err := answer(one.Name, given)
		return expected, got, err
	})
	if ran <= 20 {
		t.Fatalf("only %d vectors were read", ran)
	}
}

func TestAnInputTheRunnerDoesNotKnowIsRefused(t *testing.T) {
	if _, err := answer("setting/a", map[string]any{"name": "a", "more": 1}); err == nil || !strings.Contains(err.Error(), "does not know how to answer") {
		t.Fatalf("a key the runner does not know was answered: %v", err)
	}
	if _, err := answer("guess/a", map[string]any{}); err == nil || !strings.Contains(err.Error(), "no such kind of case") {
		t.Fatalf("a kind there is not was answered: %v", err)
	}
}

// texts is the list of texts tables holds under key.
func texts(t *testing.T, tables map[string]any, key string) []string {
	t.Helper()
	held, ok := vectors.Texts(tables[key])
	if !ok {
		t.Fatalf("the tables hold no texts under %s", key)
	}
	return held
}

func TestTheConstantsAreTheCrates(t *testing.T) {
	tables := vectors.Tables(t, "secret")
	if tables["REDACTED"] != secret.Redacted || tables["REDACTED_PREFIX"] != secret.RedactedPrefix ||
		tables["NAMED"] != secret.Named || tables["JWT"] != secret.JWT ||
		tables["STAND_IN"] != secret.StandIn {
		t.Fatalf("a redaction or the JWT pattern differs from the crate's")
	}
	for key, own := range map[string][]string{
		"CREDENTIAL_WORDS": secret.CredentialWords(),
		"ACCOUNT_WORDS":    secret.AccountWords(),
		"WHOLE_WORDS":      secret.WholeWords(),
		"SECRET_HEADERS":   secret.SecretHeaders(),
	} {
		if !slices.Equal(own, texts(t, tables, key)) {
			t.Fatalf("%s is %v, and the crate's %v", key, own, tables[key])
		}
	}
	if length, ok := vectors.Int(tables["KEY_LENGTH"]); !ok || length != secret.KeyLength {
		t.Fatalf("KEY_LENGTH is %d, and the crate's %v", secret.KeyLength, tables["KEY_LENGTH"])
	}
}
