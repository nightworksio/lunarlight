package secret_test

import (
	"context"
	"encoding/json"
	"errors"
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

// unknownKey is how the runner refuses a key it does not know.
const unknownKey = "does not know how to answer"

// worded is a withholder of a marker of words, as the crate's runner
// writes one.
var worded, _ = secret.NewWithholder("(set, not shown)")

// fields is the values of given under names, refusing a key the runner
// does not know, as the crate's runner refuses one.
func fields(given map[string]any, names ...string) ([]any, error) {
	for key := range given {
		if !slices.Contains(names, key) {
			return nil, fmt.Errorf(unknownKey+" %q", key)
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

// strict is the strict rules, showing the marker and words.
var strict, strictlyWorded = (*secret.Withholder)(nil).Strict(), worded.Strict()

// strictly is every answer a vector of strict/ holds for line.
func strictly(line string) map[string]any {
	return map[string]any{
		"withheld":    strict.Withheld(line),
		"all":         strict.WithheldBy(line, func(string) bool { return true }),
		"credentials": strict.WithoutCredentials(line),
		"path":        strict.PathWithoutCredentials(line),
		"worded":      strictlyWorded.WithheldText(line),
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

// boundRead is the hosts of a vector of bound/read/ in the form they are
// matched in, or the refusal of the entry that is no host.
func boundRead(given map[string]any) (any, error) {
	values, err := fields(given, "hosts")
	if err != nil {
		return nil, err
	}
	hosts, ok := vectors.Texts(values[0])
	if !ok {
		return nil, fmt.Errorf("hosts are no texts")
	}
	bound, err := secret.NewBound(context.Background(), hosts...)
	var refused *secret.BoundError
	if errors.As(err, &refused) {
		return map[string]any{"error": refused.Kind(), "place": refused.Place, "reason": string(refused.Reason), "at": refused.At}, nil
	}
	if err != nil {
		return nil, err
	}
	return map[string]any{"ok": bound.Hosts()}, nil
}

// renderings is what the printers a value is most often shown by write of
// each of shown: the verbs of fmt, and JSON.
func renderings(shown ...any) []string {
	var out []string
	for _, one := range shown {
		for _, verb := range []string{"%v", "%+v", "%#v", "%s", "%q"} {
			out = append(out, fmt.Sprintf(verb, one))
		}
		if written, err := json.Marshal(one); err == nil {
			out = append(out, string(written))
		}
	}
	return out
}

// optional is text where there is one, and JSON's null where there is
// none.
func optional(text string, ok bool) any {
	if !ok {
		return nil
	}
	return text
}

// binding is the binding one of a vector of bound/sent/ writes.
func binding(one any) (secret.Bound, error) {
	values, err := fields(vectors.Object(one), "hosts", "plain")
	if err != nil {
		return secret.Bound{}, err
	}
	hosts, ok := vectors.Texts(values[0])
	if !ok {
		return secret.Bound{}, fmt.Errorf("hosts are no texts")
	}
	bound, err := secret.NewBound(context.Background(), hosts...)
	if err != nil {
		return secret.Bound{}, err
	}
	if plain, _ := values[1].(bool); plain {
		bound = bound.OverPlain()
	}
	return bound, nil
}

// boundInTurn is held bound in turn to each of the bindings listed.
func boundInTurn(held secret.Secret, listed any) (secret.Secret, error) {
	bindings, _ := listed.([]any)
	for _, one := range bindings {
		bound, err := binding(one)
		if err != nil {
			return secret.Secret{}, err
		}
		held = held.BoundTo(bound)
	}
	return held, nil
}

// piece is one piece of the text of a vector of whole/ or address/.
func piece(one any) (secret.Segment, error) {
	given := vectors.Object(one)
	if _, plain := given["plain"]; plain {
		values, err := fields(given, "plain")
		if err != nil {
			return secret.Segment{}, err
		}
		text, _ := values[0].(string)
		return secret.Plain(text), nil
	}
	values, err := fields(given, "value", "name", "bound")
	if err != nil {
		return secret.Segment{}, err
	}
	value, _ := values[0].(string)
	held := secret.New(value)
	if name, named := values[1].(string); named {
		held = secret.NewNamed(name, value)
	}
	held, err = boundInTurn(held, values[2])
	return secret.Of(held), err
}

// textOf is the text of the pieces listed.
func textOf(listed any) (secret.Text, error) {
	ones, _ := listed.([]any)
	pieces := make([]secret.Segment, 0, len(ones))
	for _, one := range ones {
		read, err := piece(one)
		if err != nil {
			return secret.Text{}, err
		}
		pieces = append(pieces, read)
	}
	return secret.TextOf(pieces...), nil
}

// drawn is what is shown of each of the texts of a vector of drawn/, as the
// plain text of a URL and as a path.
func drawn(given map[string]any) (any, error) {
	values, err := fields(given, "texts")
	if err != nil {
		return nil, err
	}
	texts, ok := vectors.Texts(values[0])
	if !ok {
		return nil, fmt.Errorf("texts is no list of texts")
	}
	shown := make([]any, 0, len(texts))
	for _, text := range texts {
		shown = append(shown, map[string]any{
			"address": secret.TextOf(secret.Plain(text)).WithoutCredentials(),
			"path":    secret.PathWithoutCredentials(text),
		})
	}
	return map[string]any{"ok": shown}, nil
}

// repeated is how much is shown of a long text of each piece of a vector of
// repeated/, alone and behind a long word: as the path of a URL, as a path
// and as lines of prose.
func repeated(given map[string]any) (any, error) {
	values, err := fields(given, "repeated", "front", "bytes")
	if err != nil {
		return nil, err
	}
	pieces, ok := vectors.Texts(values[0])
	front, isText := values[1].(string)
	bytes, isCount := vectors.Int(values[2])
	if !ok || !isText || !isCount {
		return nil, fmt.Errorf("repeated is no list of texts, front no text or bytes no count")
	}
	shown := func(text string) map[string]any {
		return map[string]any{
			"address":  len(secret.TextOf(secret.Plain("https://a/" + text)).WithoutCredentials()),
			"path":     len(secret.PathWithoutCredentials(text)),
			"withheld": len(secret.WithheldText(text)),
		}
	}
	answers := make([]any, 0, len(pieces))
	for _, piece := range pieces {
		alone := strings.Repeat(piece, int(bytes)/len(piece))
		behind := strings.Repeat(front, int(bytes)) + alone
		answers = append(answers, map[string]any{"alone": shown(alone), "behind": shown(behind)})
	}
	return map[string]any{"ok": answers}, nil
}

// shownOf is what is shown of the URL of a vector of address/.
func shownOf(given map[string]any) (any, error) {
	values, err := fields(given, "address")
	if err != nil {
		return nil, err
	}
	text, err := textOf(values[0])
	return map[string]any{"ok": text.WithoutCredentials()}, err
}

// whole is the secret the text of a vector of whole/ is as a whole, or, with
// derived, the one of that value made from it, and whether any rendering of
// it shows its value.
func whole(given map[string]any) (any, error) {
	values, err := fields(given, "pieces", "derived")
	if err != nil {
		return nil, err
	}
	text, err := textOf(values[0])
	if err != nil {
		return nil, err
	}
	held := text.Whole()
	if derived, again := values[1].(string); again {
		held = text.Derived(derived)
	}
	var bound any
	if hosts, isBound := held.Bound(); isBound {
		bound = map[string]any{"hosts": hosts.Hosts(), "plain": hosts.TakesPlain()}
	}
	printed := slices.ContainsFunc(renderings(held, &held), func(one string) bool { return strings.Contains(one, held.Expose()) })
	return map[string]any{"ok": map[string]any{
		"value": held.Expose(), "name": optional(held.Name()), "bound": bound, "printed": printed,
	}}, nil
}

// boundSent is why the secret of a vector of bound/sent/, bound in turn to
// each of its bindings, is not sent to its host, and whether any rendering
// of the secret, of what a request keeps of it or of the refusal shows its
// value. With derived, it is the secret Derived makes from that one, its
// value the value followed by -derived, that is asked and shown.
func boundSent(given map[string]any) (any, error) {
	values, err := fields(given, "bound", "name", "value", "host", "secure", "derived")
	if err != nil {
		return nil, err
	}
	value, _ := values[2].(string)
	held := secret.New(value)
	if name, named := values[1].(string); named {
		held = secret.NewNamed(name, value)
	}
	held, err = boundInTurn(held, values[0])
	if err != nil {
		return nil, err
	}
	if derived, _ := values[5].(bool); derived {
		held = held.Derived(value + "-derived")
	}
	host, _ := values[3].(string)
	secure, _ := values[4].(bool)
	bound, _ := held.Bound()
	carried, _ := held.Carried()
	shown := renderings(held, &held, bound, carried)
	var told any
	var refused *secret.Misdirected
	if err := held.Misdirected(context.Background(), host, secure); errors.As(err, &refused) {
		told = map[string]any{"kind": refused.Kind(), "secret": optional(refused.Secret()), "host": optional(refused.Host())}
		shown = append(shown, renderings(refused, *refused)...)
		shown = append(shown, refused.Error())
	} else if err != nil {
		return nil, err
	}
	printed := slices.ContainsFunc(shown, func(one string) bool { return strings.Contains(one, value) })
	return map[string]any{"ok": map[string]any{"refused": told, "printed": printed}}, nil
}

// pathOf is the path of a vector of path/ as it is shown.
func pathOf(given map[string]any) (any, error) {
	values, err := fields(given, "path")
	if err != nil {
		return nil, err
	}
	path, ok := values[0].(string)
	if !ok {
		return nil, fmt.Errorf("path is no text")
	}
	return map[string]any{"ok": secret.PathWithoutCredentials(path)}, nil
}

// eachLine is what say answers of each line given holds under name.
func eachLine(given map[string]any, name string, say func(line string) map[string]any) (any, error) {
	values, err := fields(given, name)
	if err != nil {
		return nil, err
	}
	lines, ok := vectors.Texts(values[0])
	if !ok {
		return nil, fmt.Errorf("%s is no list of texts", name)
	}
	answers := make([]any, 0, len(lines))
	for _, line := range lines {
		answers = append(answers, say(line))
	}
	return map[string]any{"ok": answers}, nil
}

// answer is what this package answers for the input of name.
func answer(name string, given map[string]any) (any, error) {
	kind, rest, _ := strings.Cut(name, "/")
	if kind == "bound" {
		kind, _, _ = strings.Cut(rest, "/")
		kind = "bound/" + kind
	}
	switch kind {
	case "bound/read":
		return boundRead(given)
	case "bound/sent":
		return boundSent(given)
	case "whole":
		return whole(given)
	case "address":
		return shownOf(given)
	case "path":
		return pathOf(given)
	case "drawn":
		return drawn(given)
	case "repeated":
		return repeated(given)
	case "setting":
		values, err := fields(given, "name")
		if err != nil {
			return nil, err
		}
		setting, _ := values[0].(string)
		return map[string]any{"ok": map[string]any{"secret": secret.IsSecret(setting)}}, nil
	case "withheld":
		return eachLine(given, "lines", answered)
	case "strict":
		return eachLine(given, "strict", strictly)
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
	case "same":
		values, err := fields(given, "held", "presented")
		if err != nil {
			return nil, err
		}
		held, isHeld := values[0].(string)
		presented, isPresented := values[1].(string)
		if !isHeld || !isPresented {
			return nil, fmt.Errorf("held or presented is no text")
		}
		return map[string]any{"ok": map[string]any{"matches": secret.New(held).Matches([]byte(presented))}}, nil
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
	if ran <= 140 {
		t.Fatalf("only %d vectors were read", ran)
	}
}

func TestAnInputTheRunnerDoesNotKnowIsRefused(t *testing.T) {
	if _, err := answer("setting/a", map[string]any{"name": "a", "more": 1}); err == nil || !strings.Contains(err.Error(), unknownKey) {
		t.Fatalf("a key the runner does not know was answered: %v", err)
	}
	for _, unknown := range []string{"guess/a", "bound/guess/a", "bound"} {
		if _, err := answer(unknown, map[string]any{}); err == nil || !strings.Contains(err.Error(), unknown+": no such kind of case") {
			t.Fatalf("the kind of %s, which there is not, was answered: %v", unknown, err)
		}
	}
	if _, err := answer("bound/read/a", map[string]any{"hosts": []any{}, "more": 1}); err == nil || !strings.Contains(err.Error(), unknownKey) {
		t.Fatalf("a key of bound/read/ the runner does not know was answered: %v", err)
	}
	more := map[string]any{"hosts": []any{}, "plain": false, "more": 1}
	sent := map[string]any{"bound": []any{more}, "name": nil, "value": "v", "host": nil, "secure": true}
	if _, err := answer("bound/sent/a", sent); err == nil || !strings.Contains(err.Error(), unknownKey) {
		t.Fatalf("a key of a binding the runner does not know was answered: %v", err)
	}
	sent["more"] = 1
	if _, err := answer("bound/sent/a", sent); err == nil || !strings.Contains(err.Error(), unknownKey) {
		t.Fatalf("a key of bound/sent/ the runner does not know was answered: %v", err)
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
