package messageformat_test

import (
	"context"
	"errors"
	"strings"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/messageformat"
)

// A message written as a pseudo-localised one: the groups of the vectors,
// and beyond what they ask, the bounds and the presets held to the crate's,
// each bound at and past it, and each refusal by its type, its kind and
// its words.

// The words options past their bounds are refused in.
const (
	shareSaid     = "the text is lengthened by 200 in 100 at most"
	longSaid      = "a bracket is 16 bytes at most"
	characterSaid = "a bracket holds no control character and none of {}#'\\|.<>:"
)

// laravel is what the runner of the vectors calls a plain message of
// Laravel by, which [messageformat.Pseudo.Laravel] writes.
const laravel messageformat.Syntax = "laravel"

// pseudoOptions is the Pseudo the options of a group make, or its refusal.
func pseudoOptions(options map[string]any) (*messageformat.Pseudo, error) {
	if name, ok := vectors.Text(options["preset"]); ok {
		return messageformat.PseudoPreset(context.Background(), name)
	}
	accents, _ := options["accents"].(bool)
	share, _ := vectors.Int(options["share"])
	opening, _ := vectors.Text(options["open"])
	closing, _ := vectors.Text(options["close"])
	return messageformat.NewPseudo(context.Background(), accents, int(share), opening, closing)
}

// pseudoAnswer is what was written, or why nothing was, as a vector lists
// it: the kind, and for a message that cannot be read its first problem.
func pseudoAnswer(written string, err error) (any, error) {
	var refused *messageformat.PseudoRefusedError
	if errors.As(err, &refused) {
		return []any{refused.Kind()}, nil
	}
	var unread *messageformat.UnreadableError
	if errors.As(err, &unread) && len(unread.Problems) > 0 {
		return problems(unread.Problems)[0], nil
	}
	return written, err
}

// pseudo is each message of each group as its options write it.
func pseudo(asked any, syntax messageformat.Syntax) (any, error) {
	groups, _ := asked.([]any)
	answers := make([]any, 0, len(groups))
	for _, one := range groups {
		group := vectors.Object(one)
		made, refused := pseudoOptions(vectors.Object(group["options"]))
		answered, err := underTexts(group["messages"], func(text string) (any, error) {
			if refused != nil {
				return pseudoAnswer("", refused)
			}
			if syntax == laravel {
				return pseudoAnswer(made.Laravel(context.Background(), text))
			}
			return pseudoAnswer(made.Write(context.Background(), text, syntax))
		})
		if err != nil {
			return nil, err
		}
		answers = append(answers, answered)
	}
	return answers, nil
}

// pseudoKeeping is each text of each group as its options write it around
// the ranges under it: a text of no syntax where syntax is empty, and
// otherwise a message of it or of Laravel.
func pseudoKeeping(asked any, syntax messageformat.Syntax) (any, error) {
	groups, _ := asked.([]any)
	answers := make([]any, 0, len(groups))
	for _, one := range groups {
		group := vectors.Object(one)
		made, refused := pseudoOptions(vectors.Object(group["options"]))
		answered, err := each(group["messages"], func(text string, listed any) (any, error) {
			if refused != nil {
				return pseudoAnswer("", refused)
			}
			ranges, _ := listed.([]any)
			keep := make([][2]int, 0, len(ranges))
			for _, one := range ranges {
				places, _ := one.([]any)
				start, _ := vectors.Int(places[0])
				end, _ := vectors.Int(places[1])
				keep = append(keep, [2]int{int(start), int(end)})
			}
			switch syntax {
			case "":
				return pseudoAnswer(made.Keeping(context.Background(), text, keep))
			case laravel:
				return pseudoAnswer(made.LaravelKeeping(context.Background(), text, keep))
			default:
				return pseudoAnswer(made.WriteKeeping(context.Background(), text, syntax, keep))
			}
		})
		if err != nil {
			return nil, err
		}
		answers = append(answers, answered)
	}
	return answers, nil
}

// preset is the Pseudo of a preset there is.
func preset(t *testing.T, name string) *messageformat.Pseudo {
	t.Helper()
	made, err := messageformat.PseudoPreset(t.Context(), name)
	if err != nil {
		t.Fatalf("the preset %s was refused: %v", name, err)
	}
	return made
}

// own is the Pseudo of options within their bounds.
func own(t *testing.T, accents bool, share int, opening, closing string) *messageformat.Pseudo {
	t.Helper()
	made, err := messageformat.NewPseudo(t.Context(), accents, share, opening, closing)
	if err != nil {
		t.Fatalf("the options were refused: %v", err)
	}
	return made
}

// wrote holds what a Pseudo writes of text to wanted.
func wrote(t *testing.T, with *messageformat.Pseudo, text string, syntax messageformat.Syntax, wanted string) {
	t.Helper()
	written, err := with.Write(t.Context(), text, syntax)
	if err != nil || written != wanted {
		t.Errorf("%q was written as %q, and not as %q: %v", text, written, wanted, err)
	}
}

// refusedAs holds err to a refusal of kind, in the words said.
func refusedAs(t *testing.T, err error, kind, said string) {
	t.Helper()
	var refused *messageformat.PseudoRefusedError
	if !errors.As(err, &refused) {
		t.Fatalf("%v is no refusal of kind %s", err, kind)
	}
	if refused.Kind() != kind || refused.Error() != said {
		t.Errorf("refused as %s, %q, and not as %s, %q", refused.Kind(), refused.Error(), kind, said)
	}
	var engine *lunarlight.Error
	if !errors.As(err, &engine) || engine.Kind() != kind {
		t.Errorf("the refusal of kind %s is not read from the engine's", kind)
	}
}

func TestThePseudoBoundsAreTheCrates(t *testing.T) {
	tables := vectors.Tables(t, "messageformat")
	for name, bound := range map[string]int64{
		"PSEUDO_MOST_SHARE":         messageformat.PseudoMostShare,
		"PSEUDO_MOST_BRACKET_BYTES": messageformat.PseudoMostBracketBytes,
	} {
		if held, ok := vectors.Int(tables[name]); !ok || held != bound {
			t.Errorf("%s is %d, and the crate's %v", name, bound, tables[name])
		}
	}
}

func TestAPresetIsTheOptionsTheCrateGivesIt(t *testing.T) {
	presets := vectors.Object(vectors.Tables(t, "messageformat")["PSEUDO_PRESETS"])
	if len(presets) != 3 {
		t.Fatalf("the crate has %d presets, and not 3", len(presets))
	}
	for name, one := range presets {
		options := vectors.Object(one)
		accents, _ := options["accents"].(bool)
		share, _ := vectors.Int(options["share"])
		opening, _ := vectors.Text(options["open"])
		closing, _ := vectors.Text(options["close"])
		with := own(t, accents, int(share), opening, closing)
		for _, text := range []string{"Hello {$name}!", "{{}}", ""} {
			wanted, err := with.Write(t.Context(), text, messageformat.MF2)
			if err != nil {
				t.Fatalf("%q was not written with the options of %s: %v", text, name, err)
			}
			wrote(t, preset(t, name), text, messageformat.MF2, wanted)
		}
	}
}

func TestAMessageIsWrittenInTheSyntaxItIsReadIn(t *testing.T) {
	expanded := preset(t, "expanded")
	wrote(t, expanded, "Hello {name}!", messageformat.MF1, "[Ĥéļļö~~ {name}!~]")
	wrote(t, expanded, "Hello, {$name}!", messageformat.MF2, "[Ĥéļļö,~~~ {$name}!~]")
	wrote(t, preset(t, "accented"), "Hi", messageformat.MF2, "Ĥí")
	wrote(t, preset(t, "bracketed"), "Hi", messageformat.MF2, "[Hi]")
	wrote(t, own(t, false, messageformat.PseudoMostShare, "(", ")"), "ab", messageformat.MF1, "(ab~~~~)")
	wrote(t, own(t, true, 0, "", ""), "ab", messageformat.MF2, "áƀ")
	longest := strings.Repeat("é", messageformat.PseudoMostBracketBytes/2)
	wrote(t, own(t, false, 0, longest, longest), "a", messageformat.MF2, longest+"a"+longest)
}

func TestAPlainMessageOfLaravelIsWrittenByItsSegments(t *testing.T) {
	expanded, bracketed := preset(t, "expanded"), preset(t, "bracketed")
	for _, one := range []struct {
		with         *messageformat.Pseudo
		text, wanted string
	}{
		{expanded, "{0} None|[1,*] Some :n", "{0} [Ñöñé~~]|[1,*] [Šöɱé~~ :n]"},
		{expanded, "Hi :Name", "[Ĥí~ :Name]"},
		// What no syntax of a message reads is a text of Laravel.
		{expanded, "{a", "[{á~]"},
		{bracketed, "5", "5"},
		{bracketed, "5 a", "[5 a]"},
	} {
		written, err := one.with.Laravel(t.Context(), one.text)
		if err != nil || written != one.wanted {
			t.Errorf("%q was written as %q, and not as %q: %v", one.text, written, one.wanted, err)
		}
	}
}

func TestATextIsWrittenAroundWhatItKeeps(t *testing.T) {
	expanded := preset(t, "expanded")
	for _, one := range []struct {
		text   string
		keep   [][2]int
		wanted string
	}{
		{"Hello {{name}}!", [][2]int{{6, 14}}, "[Ĥéļļö {{name}}!~~~]"},
		{"a", nil, "[á~]"},
	} {
		written, err := expanded.Keeping(t.Context(), one.text, one.keep)
		if err != nil || written != one.wanted {
			t.Errorf("%q was written as %q, and not as %q: %v", one.text, written, one.wanted, err)
		}
	}
	for _, keep := range [][][2]int{{{2, 1}}, {{0, 3}}, {{-1, 1}}, {{0, 1}, {0, 1}}} {
		_, err := expanded.Keeping(t.Context(), "ab", keep)
		refusedAs(t, err, "keep_out_of_place", "the ranges to keep are in order, within the text and between its characters")
	}
}

func TestAMessageIsWrittenAroundWhatItKeepsInItsTexts(t *testing.T) {
	expanded := preset(t, "expanded")
	for _, one := range []struct {
		text   string
		syntax messageformat.Syntax
		keep   [][2]int
		wanted string
	}{
		{"Hi &amp; {name}", messageformat.MF1, [][2]int{{3, 8}}, "[Ĥí~ &amp; {name}]"},
		{`a \{x\} b`, messageformat.MF2, [][2]int{{2, 7}}, `[á \{x\} ƀ~]`},
		{"a", messageformat.MF2, nil, "[á~]"},
		{"Hi %s, :name", laravel, [][2]int{{3, 5}}, "[Ĥí %s,~~ :name]"},
		{"a", laravel, nil, "[á~]"},
	} {
		var written string
		var err error
		if one.syntax == laravel {
			written, err = expanded.LaravelKeeping(t.Context(), one.text, one.keep)
		} else {
			written, err = expanded.WriteKeeping(t.Context(), one.text, one.syntax, one.keep)
		}
		if err != nil || written != one.wanted {
			t.Errorf("%q was written as %q, and not as %q: %v", one.text, written, one.wanted, err)
		}
	}
	for _, keep := range [][][2]int{{{2, 1}}, {{-1, 1}}, {{0, 1}, {0, 1}}} {
		_, err := expanded.WriteKeeping(t.Context(), "ab", messageformat.MF2, keep)
		refusedAs(t, err, "keep_out_of_place", "the ranges to keep are in order, within the text and between its characters")
		_, err = expanded.LaravelKeeping(t.Context(), "ab", keep)
		refusedAs(t, err, "keep_out_of_place", "the ranges to keep are in order, within the text and between its characters")
	}
	// A message is read before its ranges are looked at.
	_, err := expanded.WriteKeeping(t.Context(), "{", messageformat.MF1, [][2]int{{-1, 1}})
	var unread *messageformat.UnreadableError
	if !errors.As(err, &unread) {
		t.Errorf("a message that cannot be read was refused with %v", err)
	}
}

func TestOptionsPastTheirBoundsAreRefusedByTheirKind(t *testing.T) {
	const share, long, character = "share_out_of_bounds", "bracket_too_long", "bracket_character"
	for _, one := range []struct {
		share            int
		opening, closing string
		kind, said       string
	}{
		{201, "", "", share, shareSaid},
		{-1, "", "", share, shareSaid},
		{1 << 30, "{", "", share, shareSaid},
		{0, strings.Repeat("x", 17), "", long, longSaid},
		{0, "", strings.Repeat("é", 8) + "x", long, longSaid},
		{0, "<{", "", character, characterSaid},
		{0, "", "\x00", character, characterSaid},
	} {
		_, err := messageformat.NewPseudo(t.Context(), true, one.share, one.opening, one.closing)
		refusedAs(t, err, one.kind, one.said)
	}
}

func TestAPresetOrASyntaxThereIsNotIsARequest(t *testing.T) {
	_, err := messageformat.PseudoPreset(t.Context(), "loud")
	if !errors.Is(err, lunarlight.ErrRequest) || err.Error() != "loud is no preset" {
		t.Errorf("a preset there is not was refused as %v", err)
	}
	_, err = preset(t, "accented").Write(t.Context(), "{", messageformat.Syntax("mf3"))
	if !errors.Is(err, lunarlight.ErrRequest) || err.Error() != "mf3 is no syntax; it is mf1 or mf2" {
		t.Errorf("a syntax there is not was refused as %v", err)
	}
}

func TestAMessageThatCannotBeReadIsTheUnreadableItIsWhereItIsParsed(t *testing.T) {
	expanded := preset(t, "expanded")
	for text, syntax := range map[string]messageformat.Syntax{
		"{a {b} c} {} {d":  messageformat.MF1,
		".match $a * {{}}": messageformat.MF2,
	} {
		var parsed, refused *messageformat.UnreadableError
		_, err := messageformat.Parse(t.Context(), text, syntax)
		if !errors.As(err, &parsed) {
			t.Fatalf("%q was read: %v", text, err)
		}
		_, err = expanded.Write(t.Context(), text, syntax)
		if !errors.As(err, &refused) {
			t.Fatalf("%q was written: %v", text, err)
		}
		same := refused.Kind() == parsed.Kind() && refused.Error() == parsed.Error()
		if !same || len(refused.Problems) == 0 || !vectors.Equal(problems(refused.Problems), problems(parsed.Problems)) {
			t.Errorf("%q was refused as %v with %v, and is read as %v with %v", text, refused, refused.Problems, parsed, parsed.Problems)
		}
	}
}

func TestWhatWouldBeWrittenTooLongIsRefused(t *testing.T) {
	most, ok := vectors.Int(vectors.Tables(t, "messageformat")["MESSAGE_MOST_BYTES"])
	if !ok {
		t.Fatal("the crate's tables name no longest message")
	}
	accented := preset(t, "accented")
	// An accented letter is two bytes.
	half := int(most) / 2
	written, err := accented.Write(t.Context(), strings.Repeat("a", half), messageformat.MF1)
	if err != nil || len(written) != int(most) {
		t.Fatalf("the longest message was written in %d bytes: %v", len(written), err)
	}
	_, err = accented.Write(t.Context(), strings.Repeat("a", half+1), messageformat.MF1)
	refusedAs(t, err, "pseudo_too_long", "the pseudo-localised message is longer than 65536 bytes")
	written, err = accented.Laravel(t.Context(), strings.Repeat("a", half))
	if err != nil || len(written) != int(most) {
		t.Fatalf("the longest message of Laravel was written in %d bytes: %v", len(written), err)
	}
	_, err = accented.Laravel(t.Context(), strings.Repeat("a", half+1))
	refusedAs(t, err, "pseudo_too_long", "the pseudo-localised message is longer than 65536 bytes")
}
