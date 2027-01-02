package openid_test

import (
	"context"
	"errors"
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/openid"
	"github.com/nightworksio/lunarlight-go/secret"
)

// Every vector of vectors/openid/, answered through this package as the
// bridge's own runner answers it, and the constants of the crate's
// tables.json. A token whose vector says `screen` is screened first, with
// no keys, and then checked whole.

// text is what given holds under name, as a text.
func text(given map[string]any, name string) string {
	held, _ := given[name].(string)
	return held
}

// seconds is whole seconds a vector writes, as a duration.
func seconds(given any) *time.Duration {
	whole, ok := vectors.Int(given)
	if !ok {
		return nil
	}
	held := time.Duration(whole) * time.Second
	return &held
}

// rules is the rules a vector writes.
func rules(given map[string]any) (openid.Rules, error) {
	issuers, okIssuers := vectors.Texts(given["issuers"])
	audiences, okAudiences := vectors.Texts(given["audiences"])
	if !okIssuers || !okAudiences {
		return openid.Rules{}, fmt.Errorf("the issuers and the audiences are lists of texts")
	}
	made := openid.Rules{
		Issuers: issuers, Audiences: audiences,
		Profile: text(given, "profile"), Leeway: seconds(given["leeway"]),
	}
	if party, ok := given["party"].(string); ok {
		made = made.WithParty(party)
	}
	if nonce, ok := given["nonce"].(string); ok {
		made = made.WithNonce(nonce)
	}
	if token, ok := given["access_token"].(string); ok {
		made = made.WithAccessToken(secret.New(token))
	}
	if code, ok := given["code"].(string); ok {
		made = made.WithCode(secret.New(code))
	}
	if age := seconds(given["max_age"]); age != nil {
		made = made.WithMaxAge(*age)
	}
	if lifetime := seconds(given["lifetime"]); lifetime != nil {
		made = made.WithLifetime(*lifetime)
	}
	made.RequireHashes, _ = given["require_hashes"].(bool)
	if algorithms, ok := vectors.Texts(given["algorithms"]); ok && given["algorithms"] != nil {
		made.Algorithms = algorithms
	}
	if bits, ok := given["fewest_rsa_bits"]; ok {
		count, err := strconv.ParseUint(fmt.Sprint(bits), 10, 64)
		if err != nil {
			return made, err
		}
		made.FewestRSABits = &count
	}
	if claims, ok := given["claims"].(map[string]any); ok {
		for name, pattern := range claims {
			written, _ := pattern.(string)
			made = made.WithClaim(name, written)
		}
	}
	return made, nil
}

// checked is the token a vector writes, held to its rules at its now:
// screened first where it says `screen`.
func checked(ctx context.Context, given map[string]any) (*openid.IDToken, error) {
	written, _ := given["now"].(string)
	now, err := time.Parse(time.RFC3339Nano, strings.ToUpper(written))
	if err != nil {
		return nil, err
	}
	clock := func() time.Time { return now }
	made, err := rules(given)
	if err != nil {
		return nil, err
	}
	token := secret.New(text(given, "token"))
	if given["screen"] == true {
		if _, err := openid.Screen(ctx, token, made, clock); err != nil {
			return nil, err
		}
	}
	keys, err := vectors.Marshal(given["jwks"])
	if err != nil {
		return nil, err
	}
	return openid.Check(ctx, token, keys, made, clock)
}

// answer is what this package answers for given.
func answer(ctx context.Context, given map[string]any) (any, error) {
	token, err := checked(ctx, given)
	var refused *openid.RefusedError
	if errors.As(err, &refused) {
		if refused.Timing == "" {
			return map[string]any{"error": refused.Kind()}, nil
		}
		return map[string]any{"error": refused.Kind(), "timing": string(refused.Timing)}, nil
	}
	if err != nil {
		return nil, err
	}
	defer token.Close()
	return map[string]any{"ok": map[string]any{"id": token.ID()}}, nil
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	vectors.AnswerEvery(t, vectors.Read(t, "openid"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(vectors.WithoutSeams(one.Text), "openid", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(t.Context(), given)
		return expected, answered, err
	})
}

// first is the first of each row of the table key of tables.
func first(tables map[string]any, key string) []string {
	rows, _ := tables[key].([]any)
	names := make([]string, 0, len(rows))
	for _, row := range rows {
		listed, _ := row.([]any)
		if len(listed) > 0 {
			name, _ := listed[0].(string)
			names = append(names, name)
		}
	}
	return names
}

func TestTheConstantsAreTheCrates(t *testing.T) {
	tables := vectors.Tables(t, "openid")
	reasons := make([]string, 0)
	for _, reason := range openid.Reasons() {
		reasons = append(reasons, string(reason))
	}
	if !slices.Equal(reasons, first(tables, "REFUSALS")) {
		t.Fatalf("the reasons are %v, and the crate's %v", reasons, first(tables, "REFUSALS"))
	}
	timings := make([]string, 0)
	for _, timing := range openid.Timings() {
		timings = append(timings, string(timing))
	}
	if !slices.Equal(timings, first(tables, "TIMINGS")) {
		t.Fatalf("the timings are %v, and the crate's %v", timings, first(tables, "TIMINGS"))
	}
	algorithms, ok := vectors.Texts(tables["ALGORITHMS"])
	if !ok || len(algorithms) == 0 {
		t.Fatalf("the crate's algorithms are %v", tables["ALGORITHMS"])
	}
	for _, name := range append(algorithms, "HS256", "none", "rs256") {
		is, err := openid.IsAlgorithm(t.Context(), name)
		if err != nil || is != slices.Contains(algorithms, name) {
			t.Errorf("%s is an algorithm: %v, with %v", name, is, err)
		}
	}
}

// documented is each constant of the type named typed that openid.go
// declares, as its value and what its comment says after its name.
func documented(t *testing.T, typed string) [][2]string {
	t.Helper()
	file, err := parser.ParseFile(token.NewFileSet(), "openid.go", nil, parser.ParseComments)
	if err != nil {
		t.Fatal(err)
	}
	var found [][2]string
	ast.Inspect(file, func(node ast.Node) bool {
		constant, ok := node.(*ast.ValueSpec)
		if !ok {
			return true
		}
		if of, ok := constant.Type.(*ast.Ident); !ok || of.Name != typed {
			return true
		}
		value, ok := constant.Values[0].(*ast.BasicLit)
		if !ok {
			t.Fatalf("%s is no literal", constant.Names[0])
		}
		name, err := strconv.Unquote(value.Value)
		if err != nil {
			t.Fatal(err)
		}
		said := strings.Join(strings.Fields(constant.Doc.Text()), " ")
		found = append(found, [2]string{name, strings.TrimPrefix(said, constant.Names[0].Name+": ")})
		return true
	})
	return found
}

func TestWhatAReasonSaysIsWhatTheCratesCatalogDoes(t *testing.T) {
	tables := vectors.Tables(t, "openid")
	for _, one := range []struct{ typed, key, before string }{
		{"Reason", "REFUSALS", ""},
		{"Timing", "TIMINGS", "it "},
	} {
		rows, _ := tables[one.key].([]any)
		held := make([][2]string, 0, len(rows))
		for _, row := range rows {
			listed, ok := vectors.Texts(row)
			if !ok || len(listed) != 2 {
				t.Fatalf("%v is no name with what it says", row)
			}
			held = append(held, [2]string{listed[0], one.before + listed[1] + "."})
		}
		if said := documented(t, one.typed); !slices.Equal(said, held) {
			t.Fatalf("the comments of %s say %q, and the crate %q", one.typed, said, held)
		}
	}
}
