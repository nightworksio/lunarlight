package cassette_test

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/cassette"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/redact"
	"github.com/nightworksio/lunarlight-go/secret"
)

// Every vector of vectors/cassette/, answered through this package as the
// bridge's own runner answers it: each cassette read, replayed or scrubbed
// as the vector asks.

// files is every file of vectors/cassette/, by its path under it.
type files map[string]string

// text is the text of the cassette given holds or names, and whether it is
// a file.
func (held files) text(given map[string]any) (string, bool, error) {
	if file, ok := given["file"].(string); ok {
		name, _ := strings.CutPrefix(file, "../")
		text, ok := held[name]
		if !ok {
			return "", false, fmt.Errorf("%s is no file", name)
		}
		return text, true, nil
	}
	written, err := vectors.Marshal(given["cassette"])
	return string(written), false, err
}

// kind is the kind of the engine's failure err, where it is one.
func kind(err error) (string, bool) {
	var said *lunarlight.Error
	if errors.As(err, &said) {
		return said.Kind(), true
	}
	return "", false
}

// rules is the rules of the replay given asks for.
func rules(given map[string]any) cassette.Rules {
	matching := vectors.Object(given["matching"])
	paths, _ := vectors.Texts(matching["paths"])
	headers, _ := vectors.Texts(matching["headers"])
	query, _ := vectors.Texts(matching["query"])
	return cassette.Rules{
		Matching:  cassette.Matching{Paths: paths, Query: query, Headers: headers},
		Repeating: given["repeating"] == true,
		InOrder:   given["in_order"] == true,
	}
}

// unmatched is how many requests the replay held no answer to so far.
func unmatched(ctx context.Context, replay *cassette.Replay) int {
	var strayed *cassette.StrayedError
	if errors.As(replay.Finish(ctx), &strayed) {
		return len(strayed.Unmatched)
	}
	return 0
}

// kept is the body of response as a vector writes it: its text, or null
// where the cassette did not keep it.
func kept(response cassette.Response) any {
	if !response.Kept {
		return nil
	}
	return string(response.Body)
}

// request is a request a vector writes.
func request(asked map[string]any) cassette.Request {
	method, _ := asked["method"].(string)
	url, _ := asked["url"].(string)
	body, _ := asked["body"].(string)
	made := cassette.Request{Method: method, URL: secret.TextOf(secret.Plain(url)), Body: []byte(body)}
	listed, _ := asked["headers"].([]any)
	for _, one := range listed {
		pair, _ := one.([]any)
		if len(pair) != 2 {
			continue
		}
		name, _ := pair[0].(string)
		value, _ := pair[1].(string)
		made.Headers = append(made.Headers, secret.Header{Name: name, Value: secret.TextOf(secret.Plain(value))})
	}
	return made
}

// replayed is what a replay of held answers the requests of given, as the
// vectors write it, or the error of a path template it cannot read.
func replayed(ctx context.Context, given map[string]any, held *cassette.Cassette) (any, error) {
	replay, err := cassette.NewReplay(ctx, held, rules(given))
	if found, ok := kind(err); ok {
		return map[string]any{"error": found}, nil
	}
	if err != nil {
		return nil, err
	}
	defer replay.Close()
	answers := []any{}
	before := 0
	asked, _ := given["requests"].([]any)
	for _, one := range asked {
		response, err := replay.Send(ctx, request(vectors.Object(one)))
		now := unmatched(ctx, replay)
		var went *cassette.UnansweredError
		switch {
		case err == nil:
			answers = append(answers, map[string]any{"status": response.Status, "headers": native.Pairs(response.Headers), "body": kept(response)})
		case now > before:
			answers = append(answers, nil)
		case errors.As(err, &went):
			answers = append(answers, map[string]any{"failure": went.Kind()})
		default:
			found, ok := kind(err)
			if !ok {
				return nil, err
			}
			answers = append(answers, map[string]any{"failure": found})
		}
		before = now
	}
	unused := []any{}
	var strayed *cassette.StrayedError
	if errors.As(replay.Finish(ctx), &strayed) {
		for _, one := range strayed.Unused {
			unused = append(unused, one.Place)
		}
	}
	return map[string]any{"ok": map[string]any{"answers": answers, "unmatched": before, "unused": unused}}, nil
}

// rest is scrub with what given says it replaces, renumbers and keeps.
func rest(scrub cassette.Scrub, given map[string]any) (cassette.Scrub, error) {
	replacing, _ := given["replacing"].([]any)
	for _, one := range replacing {
		pair, ok := vectors.Texts(one)
		if !ok || len(pair) != 2 {
			return scrub, fmt.Errorf("%v is no pair", one)
		}
		scrub.Replacing = append(scrub.Replacing, cassette.Replacement{Secret: secret.New(pair[0]), With: pair[1]})
	}
	if ids, ok := given["renumbering"].(map[string]any); ok {
		fewest, _ := vectors.Int(ids["fewest"])
		most, _ := vectors.Int(ids["most"])
		first, _ := vectors.Int(ids["first"])
		scrub.Renumbering = &cassette.Renumbering{Fewest: int(fewest), Most: int(most), First: uint64(first)}
	}
	scrub.Keeping, _ = vectors.Texts(given["keeping"])
	scrub.Showing, _ = vectors.Texts(given["showing"])
	if most, ok := vectors.Int(given["at_most"]); ok {
		bytes := uint64(most)
		scrub.AtMost = &bytes
	}
	return scrub, nil
}

// scrubbed is what a scrub of the rules given makes of held: the shapes it
// names beside those that ship, the secrets it knows, and what it replaces,
// renumbers and keeps.
func scrubbed(ctx context.Context, given map[string]any, held *cassette.Cassette) (any, error) {
	shapes, err := redact.Standard(ctx)
	if err != nil {
		return nil, err
	}
	named, _ := given["shapes"].([]any)
	for _, one := range named {
		shape := vectors.Object(one)
		name, _ := shape["name"].(string)
		var made redact.Shape
		if after, ok := shape["after"].(string); ok {
			made, err = redact.SegmentAfter(ctx, name, after)
		} else {
			pattern, _ := shape["pattern"].(string)
			made, err = redact.NewShape(ctx, name, pattern, nil, "")
		}
		if err != nil {
			return nil, err
		}
		shapes = append(shapes, made)
	}
	known, _ := vectors.Texts(given["knowing"])
	knowing := make([]secret.Secret, 0, len(known))
	for _, value := range known {
		knowing = append(knowing, secret.New(value))
	}
	scrub, err := rest(cassette.Scrub{Shapes: shapes, Knowing: knowing}, given)
	if err != nil {
		return nil, err
	}
	scrubbed, err := held.Scrubbed(ctx, scrub)
	if found, ok := kind(err); ok {
		return map[string]any{"error": found}, nil
	}
	if err != nil {
		return nil, err
	}
	defer scrubbed.Close()
	exchanges, err := scrubbed.Exchanges(ctx)
	if err != nil {
		return nil, err
	}
	decoded, err := vectors.Decode(exchanges)
	return map[string]any{"ok": decoded}, err
}

// answer is what this package answers given, in the shape of its expect.
func (held files) answer(ctx context.Context, name string, given map[string]any) (any, error) {
	text, isFile, err := held.text(given)
	if err != nil {
		return nil, err
	}
	limits := vectors.Object(given["limits"])
	var read *cassette.Cassette
	if bytes, ok := vectors.Int(limits["bytes"]); ok {
		read, err = cassette.ReadWithin(ctx, text, uint64(bytes))
	} else {
		read, err = cassette.Read(ctx, text)
	}
	var unread *cassette.ReadError
	if errors.As(err, &unread) {
		if unread.Meant != "" {
			return map[string]any{"error": unread.Kind(), "meant": unread.Meant}, nil
		}
		return map[string]any{"error": unread.Kind()}, nil
	}
	if found, ok := kind(err); ok {
		return map[string]any{"error": found}, nil
	}
	if err != nil {
		return nil, err
	}
	defer read.Close()
	if _, limited := given["limits"]; isFile && !limited {
		written, err := read.Written(ctx)
		if err != nil {
			return nil, err
		}
		if written != text {
			return nil, fmt.Errorf("%s is written again otherwise", name)
		}
	}
	if _, ok := given["requests"].([]any); ok {
		return replayed(ctx, given, read)
	}
	if scrub, ok := given["scrub"].(map[string]any); ok {
		return scrubbed(ctx, scrub, read)
	}
	exchanges, err := read.Exchanges(ctx)
	if err != nil {
		return nil, err
	}
	decoded, err := vectors.Decode(exchanges)
	return map[string]any{"ok": decoded}, err
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	held := files{}
	for _, file := range vectors.Files(t, "cassette") {
		held[file.Name] = string(file.Bytes)
	}
	ran := vectors.AnswerEvery(t, vectors.Read(t, "cassette"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "cassette", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := held.answer(t.Context(), one.Name, given)
		return expected, answered, err
	})
	if ran <= 50 {
		t.Fatalf("vectors/cassette holds %d vectors", ran)
	}
}
