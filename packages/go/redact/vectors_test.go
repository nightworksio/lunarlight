package redact_test

import (
	"context"
	"errors"
	"fmt"
	"strconv"
	"strings"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/redact"
	"github.com/nightworksio/lunarlight-go/secret"
)

// Every vector of vectors/redact/, answered through this package as the
// bridge's own runner answers it, and the constants of the crate's
// tables.json. What an input holds is in vectors/redact/README.md.

// refused is the kind a failure of this package's own is, and false for
// any other failure, which fails the case.
func refused(err error) (string, bool) {
	var rule *redact.RuleError
	if errors.As(err, &rule) {
		return rule.Kind(), true
	}
	if errors.Is(err, redact.ErrTooMany) || errors.Is(err, redact.ErrLeak) {
		var said *lunarlight.Error
		errors.As(err, &said)
		return said.Kind(), true
	}
	// A setting of the values learned that the engine cannot take.
	var said *lunarlight.Error
	if errors.As(err, &said) && said.Kind() == lunarlight.Request {
		return said.Kind(), true
	}
	return "", false
}

// texts is the texts of value, which a vector writes as a list of texts.
func texts(value any) ([]string, error) {
	listed, ok := vectors.Texts(value)
	if !ok {
		return nil, fmt.Errorf("%v is no list of texts", value)
	}
	return listed, nil
}

// keys is the keys of a vector's rules, as the bridge reads them: every
// set in its order, then the names, the words and the endings.
func keys(given map[string]any) (redact.Keys, error) {
	made := redact.NoKeys()
	sets, err := texts(given["sets"])
	if err != nil {
		return made, err
	}
	for _, one := range sets {
		switch one {
		case "credentials":
			made = made.And(redact.Credentials())
		case "private_content":
			made = made.And(redact.PrivateContent())
		case "settings":
			made = made.And(redact.Settings())
		default:
			return made, fmt.Errorf("%s is no set of keys", one)
		}
	}
	named, errNamed := texts(given["named"])
	holding, errHolding := texts(given["holding"])
	ending, errEnding := texts(given["ending"])
	if err := errors.Join(errNamed, errHolding, errEnding); err != nil {
		return made, err
	}
	return made.Named(named...).Holding(holding...).Ending(ending...), nil
}

// shape is a shape a vector writes.
func shape(given map[string]any) (redact.Shape, error) {
	name, _ := given["name"].(string)
	if after, ok := given["after"].(string); ok {
		return redact.SegmentAfter(context.Background(), name, after)
	}
	pattern, _ := given["pattern"].(string)
	checksum, _ := given["checksum"].(string)
	var proofs []string
	switch proof := given["proof"].(type) {
	case string:
		proofs = []string{proof}
	case []any:
		var err error
		if proofs, err = texts(proof); err != nil {
			return redact.Shape{}, err
		}
	}
	return redact.NewShape(context.Background(), name, pattern, proofs, redact.Checksum(checksum))
}

// known is a secret a vector writes, `{ "value", "name" }`.
func known(given any) secret.Secret {
	held := vectors.Object(given)
	value, _ := held["value"].(string)
	if name, ok := held["name"].(string); ok {
		return secret.NewNamed(name, value)
	}
	return secret.New(value)
}

// carried is the secret given names, carrying when it expires where it
// says.
func carried(given any) (secret.Secret, error) {
	held := known(given)
	written, ok := vectors.Object(given)["expires"]
	if !ok {
		return held, nil
	}
	expires, err := moment(written)
	return held.WithExpires(expires), err
}

// rules is the rules of a vector, as this package's options: none is what
// ships.
func rules(given map[string]any) ([]redact.Option, error) {
	held := vectors.Object(given["rules"])
	var made []redact.Option
	if marker, ok := held["marker"]; ok {
		text, _ := marker.(string)
		made = append(made, redact.WithMarker(text))
	}
	if named, ok := held["named_known"].(bool); ok {
		made = append(made, redact.WithNamedKnown(named))
	}
	if written, ok := held["keys"]; ok {
		keys, err := keys(vectors.Object(written))
		if err != nil {
			return nil, err
		}
		made = append(made, redact.WithKeys(keys))
	}
	if written, ok := held["shapes"]; ok {
		listed, _ := written.([]any)
		shapes := make([]redact.Shape, 0, len(listed))
		for _, one := range listed {
			made, err := shape(vectors.Object(one))
			if err != nil {
				return nil, err
			}
			shapes = append(shapes, made)
		}
		made = append(made, redact.WithShapes(shapes...))
	}
	listed, _ := held["known"].([]any)
	for _, one := range listed {
		if replacement, ok := vectors.Object(one)["replacement"].(string); ok {
			made = append(made, redact.WithKnownAs(replacement, known(one)))
		} else {
			made = append(made, redact.WithKnown(known(one)))
		}
	}
	if shortest, ok := vectors.Int(held["shortest_known"]); ok {
		made = append(made, redact.WithShortestKnown(uint32(shortest)))
	}
	if written, ok := held["references"]; ok {
		references, err := keys(vectors.Object(written))
		if err != nil {
			return nil, err
		}
		made = append(made, redact.WithReferences(references))
	}
	handed, _ := held["handed"].([]any)
	for _, one := range handed {
		text, _ := one.(string)
		made = append(made, redact.WithHanded(secret.New(text)))
	}
	return append(made, drawing(held)...), nil
}

// drawing is the option of the key the rules held draw markers with, or
// none where they name none.
func drawing(held map[string]any) []redact.Option {
	key, ok := held["marker_key"].(string)
	if !ok {
		return nil
	}
	return []redact.Option{redact.WithMarkerKey(secret.New(key))}
}

// moment is the instant text writes.
func moment(text any) (time.Time, error) {
	written, _ := text.(string)
	return time.Parse(time.RFC3339Nano, written)
}

// gated is what a gate of the secrets of given answers.
func gated(given map[string]any) (any, error) {
	written, err := texts(given["gate"])
	if err != nil {
		return nil, err
	}
	secrets := make([]secret.Secret, 0, len(written))
	for _, one := range written {
		secrets = append(secrets, secret.New(one))
	}
	gate, err := redact.NewGate(context.Background(), secrets)
	if err != nil {
		return nil, err
	}
	defer gate.Close()
	if text, ok := given["finds"].(string); ok {
		return gate.Finds(context.Background(), []byte(text))
	}
	if text, ok := given["checked"].(string); ok {
		checked, err := gate.Check(context.Background(), text)
		return map[string]any{"text": checked.Text()}, err
	}
	options, err := rules(given)
	if err != nil {
		return nil, err
	}
	redactor, err := redact.New(context.Background(), options...)
	if err != nil {
		return nil, err
	}
	text, _ := given["redacted"].(string)
	checked, err := gate.Redacted(context.Background(), redactor, text)
	return map[string]any{"text": checked.Text()}, err
}

// compared is the first difference of the two values given compares.
func compared(given map[string]any) (any, error) {
	fresh := redact.StandardFresh()
	if written, ok := given["fresh"].(map[string]any); ok {
		fresh.UUIDs = written["uuids"] != false
		fresh.Moments = written["moments"] != false
		if hex, ok := written["hex"].([]any); ok {
			fresh.Hex = nil
			for _, one := range hex {
				digits, _ := vectors.Int(one)
				fresh.Hex = append(fresh.Hex, uint32(digits))
			}
		}
	}
	alike, err := redact.NewAlike(context.Background(), fresh)
	if err != nil {
		return nil, err
	}
	defer alike.Close()
	held, errHeld := vectors.Marshal(given["held"])
	taken, errTaken := vectors.Marshal(given["taken"])
	if err := errors.Join(errHeld, errTaken); err != nil {
		return nil, err
	}
	difference, err := alike.DifferenceJSON(context.Background(), held, taken)
	if difference == nil {
		return map[string]any{"difference": nil}, err
	}
	return map[string]any{"difference": difference}, err
}

// seconds is the whole seconds a vector writes, as a duration.
func seconds(given any) time.Duration {
	whole, _ := vectors.Int(given)
	return time.Duration(whole) * time.Second
}

// learnedOf is the values a vector's learned sets up.
func learnedOf(given map[string]any, now *time.Time) (*redact.Learned, error) {
	held := vectors.Object(given["learned"])
	shortest, _ := vectors.Int(held["shortest"])
	options, err := rules(given)
	if err != nil {
		return nil, err
	}
	learned, err := redact.NewLearned(context.Background(), uint32(shortest), options...)
	// A timed of system leaves the clock the values are made with.
	timed, ok := held["timed"]
	switch {
	case err != nil:
	case !ok:
		learned, err = learned.ForGood(context.Background())
	case timed != "system":
		if *now, err = moment(timed); err == nil {
			learned, err = learned.Timed(context.Background(), func() time.Time { return *now })
		}
	}
	if many, ok := held["many"]; ok && err == nil {
		count, _ := vectors.Int(many)
		learned, err = learned.CrowdedPast(context.Background(), uint32(count))
	}
	if margin, ok := held["margin"]; ok && err == nil {
		learned, err = learned.Margin(context.Background(), seconds(margin))
	}
	if retained, ok := held["retained"]; ok && err == nil {
		learned, err = learned.Retained(context.Background(), seconds(retained))
	}
	if held["spelled"] == true && err == nil {
		learned, err = learned.Spelled(context.Background())
	}
	return learned, err
}

// step is the answer of one step to learned.
func step(learned *redact.Learned, now *time.Time, what string, one any) (any, error) {
	switch what {
	case "keep":
		held, err := carried(one)
		if err != nil {
			return nil, err
		}
		return nil, learned.Keep(context.Background(), held)
	case "keep_until":
		expires, err := moment(vectors.Object(one)["expires"])
		if err != nil {
			return nil, err
		}
		return nil, learned.KeepUntil(context.Background(), known(one), expires)
	case "sent":
		pieces, _ := one.([]any)
		var text secret.Text
		for _, piece := range pieces {
			written := vectors.Object(piece)
			if given, ok := written["secret"]; ok {
				held, err := carried(given)
				if err != nil {
					return nil, err
				}
				text = text.AndSecret(held)
			} else {
				plain, _ := written["plain"].(string)
				text = text.And(plain)
			}
		}
		return nil, learned.Sent(context.Background(), text)
	case "at":
		if one == nil {
			// Past the last instant the engine reads: what reads it is refused.
			*now = time.Unix(1_000_000_000_000, 0)
			if _, _, err := learned.Crowded(context.Background()); err == nil {
				return nil, errors.New("a time past the last there is was told")
			}
			return nil, nil
		}
		at, err := moment(one)
		*now = at
		return nil, err
	case "crowded":
		count, crowded, err := learned.Crowded(context.Background())
		if !crowded {
			return nil, err
		}
		return count, err
	case "many":
		return learned.Many(context.Background())
	case "text":
		redactor, err := learned.Redactor(context.Background())
		if err != nil {
			return nil, err
		}
		defer redactor.Close()
		given, _ := one.(string)
		report := redact.Report{}
		text, err := redactor.Text(context.Background(), given, report)
		return map[string]any{"text": text, "report": report}, err
	default:
		return nil, fmt.Errorf("%s is no step", what)
	}
}

// learning is the answer of each step to values learned as given says.
func learning(given map[string]any) (any, error) {
	var now time.Time
	learned, err := learnedOf(given, &now)
	if err != nil {
		return nil, err
	}
	defer learned.Close()
	steps, _ := given["steps"].([]any)
	answers := make([]any, 0, len(steps))
	for _, one := range steps {
		for what, held := range vectors.Object(one) {
			answer, err := step(learned, &now, what, held)
			if err != nil {
				return nil, err
			}
			answers = append(answers, answer)
		}
	}
	return answers, nil
}

// streamed is what a stream answers for pieces.
func streamed(stream *redact.Stream, pieces [][]byte) (map[string]any, error) {
	defer stream.Close()
	var out []byte
	for _, piece := range pieces {
		pushed, err := stream.Push(context.Background(), piece)
		if err != nil {
			return nil, err
		}
		out = append(out, pushed...)
	}
	rest, err := stream.Finish(context.Background())
	if err != nil {
		return nil, err
	}
	report, err := stream.Report(context.Background())
	return map[string]any{"text": string(append(out, rest...)), "report": report}, err
}

// text is what the redactor answers for given, held to be the same twice
// and through a stream cut at every byte.
func text(redactor *redact.Redactor, given string) (any, error) {
	report := redact.Report{}
	once, err := redactor.Text(context.Background(), given, report)
	if err != nil {
		return nil, err
	}
	answer := map[string]any{"text": once, "report": report}
	again := redact.Report{}
	if twice, err := redactor.Text(context.Background(), once, again); err != nil || twice != once || len(again) > 0 {
		return nil, fmt.Errorf("redacting twice is not redacting once: %q, %v, %v", twice, again, err)
	}
	if batch, err := redactor.Texts(context.Background(), []string{given}, nil); err != nil || len(batch) != 1 || batch[0] != once {
		return nil, fmt.Errorf("the batch answers otherwise: %q, %v", batch, err)
	}
	normal, err := vectors.Normal(answer)
	if err != nil {
		return nil, err
	}
	raw := []byte(given)
	// A stream removes a line past its bound, and a text has none. So one that is
	// longer is read by a stream that holds all of it, cut at a few places. The
	// engine's own runner cuts every other text at each byte, so here a long one is
	// cut at some of them: what is asked is that the pieces reach the engine.
	step := 1
	switch {
	case len(raw) > redact.LongestLine:
		step = len(raw)/4 + 1
	case len(raw) > 1024:
		step = len(raw)/256 + 1
	}
	for at := 0; at <= len(raw); at += step {
		stream, err := redactor.StreamWithLongestLine(context.Background(), uint32(max(len(raw), redact.LongestLine)))
		if err != nil {
			return nil, err
		}
		cut, err := streamed(stream, [][]byte{raw[:at], raw[at:]})
		if err != nil {
			return nil, err
		}
		if again, err := vectors.Normal(cut); err != nil || !vectors.Equal(again, normal) {
			return nil, fmt.Errorf("cut at %d, the stream answers %v", at, cut)
		}
	}
	return answer, nil
}

// value is what the redactor answers for the JSON text given, held to be
// the same twice.
func value(redactor *redact.Redactor, given []byte) (map[string]any, error) {
	report := redact.Report{}
	once, err := redactor.ValueJSON(context.Background(), given, report)
	if err != nil {
		return nil, err
	}
	again := redact.Report{}
	twice, err := redactor.ValueJSON(context.Background(), once, again)
	if err != nil {
		return nil, err
	}
	read, errOnce := vectors.Decode(once)
	readAgain, errTwice := vectors.Decode(twice)
	if err := errors.Join(errOnce, errTwice); err != nil {
		return nil, err
	}
	if !vectors.Equal(read, readAgain) || len(again) > 0 {
		return nil, fmt.Errorf("redacting a value twice is not redacting it once: %v", again)
	}
	return map[string]any{"value": read, "report": report}, nil
}

// redacted is what a redactor of the rules of given answers, of the one
// input given holds.
func redacted(given map[string]any) (any, error) {
	options, err := rules(given)
	if err != nil {
		return nil, err
	}
	redactor, err := redact.New(context.Background(), options...)
	if err != nil {
		return nil, err
	}
	defer redactor.Close()
	if given["left_out"] == true {
		return redactor.LeftOut(context.Background())
	}
	if held, ok := given["value"]; ok {
		written, err := vectors.Marshal(held)
		if err != nil {
			return nil, err
		}
		return value(redactor, written)
	}
	if held, ok := given["nested"].(map[string]any); ok {
		return redactedNested(redactor, held)
	}
	if held, ok := given["repeated"].(map[string]any); ok {
		return redactedRepeated(redactor, held)
	}
	if held, ok := given["text"].(string); ok {
		return text(redactor, held)
	}
	if held, ok := given["taken"].(string); ok {
		return redactedTaken(redactor, held)
	}
	if held, ok := given["scan"].(string); ok {
		return redactor.Scan(context.Background(), held)
	}
	if _, ok := given["pieces"]; ok {
		return redactedPieces(redactor, given)
	}
	return keptLines(redactor, given["lines"])
}

// redactedNested is the value held describes, nested, redacted, and the
// answer described as held was.
func redactedNested(redactor *redact.Redactor, held map[string]any) (any, error) {
	written, ok := vectors.Nest(held)
	if !ok {
		return nil, fmt.Errorf("%v describes no nesting", held)
	}
	answer, err := value(redactor, written)
	if err != nil {
		return nil, err
	}
	described, ok := vectors.Described(held, answer["value"])
	if !ok {
		return nil, fmt.Errorf("the answer is not of the nesting given")
	}
	return map[string]any{"nested": described, "report": answer["report"]}, nil
}

// redactedRepeated is the list of equal items held describes, redacted,
// and the answer described as held was.
func redactedRepeated(redactor *redact.Redactor, held map[string]any) (any, error) {
	written, ok := vectors.Repeat(held)
	if !ok {
		return nil, fmt.Errorf("%v describes no list", held)
	}
	answer, err := value(redactor, written)
	if err != nil {
		return nil, err
	}
	repeated, ok := vectors.Repeated(answer["value"])
	if !ok {
		return nil, fmt.Errorf("the answer is no list of equal items")
	}
	return map[string]any{"repeated": repeated, "report": answer["report"]}, nil
}

// redactedTaken is held redacted, and the values the redactor takes out of
// it.
func redactedTaken(redactor *redact.Redactor, held string) (any, error) {
	once, err := redactor.Text(context.Background(), held, nil)
	if err != nil {
		return nil, err
	}
	taken, err := redactor.Taken(context.Background(), held)
	values := make([]string, 0, len(taken))
	for _, one := range taken {
		values = append(values, one.Expose())
	}
	return map[string]any{"text": once, "taken": values}, err
}

// redactedPieces is the pieces given lists, redacted by a stream, cut at
// its longest line where given names one.
func redactedPieces(redactor *redact.Redactor, given map[string]any) (any, error) {
	pieces, err := texts(given["pieces"])
	if err != nil {
		return nil, err
	}
	var stream *redact.Stream
	if longest, ok := vectors.Int(given["longest_line"]); ok {
		stream, err = redactor.StreamWithLongestLine(context.Background(), uint32(longest))
	} else {
		stream, err = redactor.Stream(context.Background())
	}
	if err != nil {
		return nil, err
	}
	raw := make([][]byte, 0, len(pieces))
	for _, piece := range pieces {
		raw = append(raw, []byte(piece))
	}
	return streamed(stream, raw)
}

// keptLines is every one of the lines listed that the redactor changes.
func keptLines(redactor *redact.Redactor, listed any) (any, error) {
	lines, err := texts(listed)
	if err != nil || len(lines) == 0 {
		return nil, fmt.Errorf("there is nothing to redact: %v", err)
	}
	kept := []string{}
	for _, line := range lines {
		once, err := redactor.Text(context.Background(), line, nil)
		if err != nil {
			return nil, err
		}
		if once != line {
			kept = append(kept, line)
		}
	}
	return kept, nil
}

// spelled is every spelling of the text given, in either case and not.
func spelled(given string) (any, error) {
	held := secret.New(given)
	plain, errPlain := redact.Spellings(context.Background(), held)
	either, errEither := redact.SpellingsInEitherCase(context.Background(), held)
	exposed := func(secrets []secret.Secret) []string {
		values := make([]string, 0, len(secrets))
		for _, one := range secrets {
			values = append(values, one.Expose())
		}
		return values
	}
	return map[string]any{"spellings": exposed(plain), "either_case": exposed(either)}, errors.Join(errPlain, errEither)
}

// answer is what this package answers for given.
func answer(given map[string]any) (any, error) {
	if held, ok := given["spell"].(string); ok {
		return spelled(held)
	}
	if name, ok := given["reference"].(string); ok {
		is, err := redact.IsReference(context.Background(), name)
		return map[string]any{"is": is}, err
	}
	if name, ok := given["holds"].(string); ok {
		held, err := keys(vectors.Object(given["keys"]))
		if err != nil {
			return nil, err
		}
		is, err := held.Holds(context.Background(), name)
		return map[string]any{"is": is}, err
	}
	if _, ok := given["gate"]; ok {
		return gated(given)
	}
	if held, ok := given["alike"]; ok {
		return compared(vectors.Object(held))
	}
	if _, ok := given["learned"]; ok {
		return learning(given)
	}
	return redacted(given)
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	vectors.AnswerEvery(t, vectors.Read(t, "redact"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(vectors.WithoutSeams(one.Text), "redact", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(given)
		if err == nil {
			return expected, map[string]any{"ok": answered}, nil
		}
		if kind, ok := refused(err); ok {
			return expected, map[string]any{"error": kind}, nil
		}
		return expected, nil, err
	})
}

func TestTheConstantsAreTheCrates(t *testing.T) {
	tables := vectors.Tables(t, "redact")
	if longest, ok := vectors.Int(tables["LONGEST_LINE"]); !ok || longest != redact.LongestLine {
		t.Fatalf("LongestLine is %d, and the crate's LONGEST_LINE %v", redact.LongestLine, tables["LONGEST_LINE"])
	}
	for name, ours := range map[string]int64{
		"MOST_BYTES":      redact.ReferenceMostBytes,
		"MOST_WORD_BYTES": redact.ReferenceMostWordBytes,
	} {
		if held, ok := vectors.Int(tables[name]); !ok || held != ours {
			t.Fatalf("the bound is %d, and the crate's %s %v", ours, name, tables[name])
		}
	}
	if redact.Marker != secret.Redacted {
		t.Fatal("the marker is not the secret's redaction")
	}
	shapes, err := redact.Standard(t.Context())
	if err != nil {
		t.Fatal(err)
	}
	rows, _ := tables["SHAPES"].([]any)
	if len(rows) != len(shapes) {
		t.Fatalf("%d shapes ship, and the crate's tables hold %d", len(shapes), len(rows))
	}
	for at, row := range rows {
		listed, _ := row.([]any)
		if len(listed) == 0 || listed[0] != shapes[at].Name() {
			t.Fatalf("shape %d is %s, and the crate's %v", at, shapes[at].Name(), row)
		}
	}
}

// The tables do not hold MOST_VALUES, so the engine is asked: a list of
// MostValues-1 items is read, with the list itself MostValues values, and
// one more item is refused, naming the bound.
func TestMostValuesIsTheEnginesBound(t *testing.T) {
	redactor, err := redact.New(t.Context())
	if err != nil {
		t.Fatal(err)
	}
	defer redactor.Close()
	list := func(items int) []byte {
		return []byte("[" + strings.TrimSuffix(strings.Repeat("0,", items), ",") + "]")
	}
	if _, err := redactor.ValueJSON(t.Context(), list(redact.MostValues-1), nil); err != nil {
		t.Fatalf("a value of MostValues values is refused: %v", err)
	}
	_, err = redactor.ValueJSON(t.Context(), list(redact.MostValues), nil)
	if !errors.Is(err, redact.ErrTooMany) || !strings.Contains(err.Error(), strconv.Itoa(redact.MostValues)) {
		t.Fatalf("a value of one more is answered %v", err)
	}
}
