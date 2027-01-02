package locale_test

import (
	"context"
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/locale"
)

// A tag and a range are their text, and are freed by their Close, after
// which each call of them is refused.

// tag is the tag text writes.
func tag(t *testing.T, text string) *locale.Tag {
	t.Helper()
	made, err := locale.ParseTag(t.Context(), text)
	if err != nil {
		t.Fatal(err)
	}
	return made
}

func TestTheRangeOfATagMatchesItAndWhatIsMoreSpecific(t *testing.T) {
	dutch, belgian, german := tag(t, "nl"), tag(t, "nl-BE"), tag(t, "de")
	wanted, err := locale.RangeOf(t.Context(), dutch)
	if err != nil {
		t.Fatal(err)
	}
	defer wanted.Close()
	if wanted.Text() != "nl" || wanted.String() != "nl" || dutch.String() != "nl" {
		t.Errorf("the range is %s, of the tag %s", wanted, dutch)
	}
	for _, each := range []struct {
		tag     *locale.Tag
		matches bool
	}{{dutch, true}, {belgian, true}, {german, false}} {
		if matches, err := wanted.Matches(t.Context(), each.tag); err != nil || matches != each.matches {
			t.Errorf("the range %s matches %s: %v, %v", wanted, each.tag, matches, err)
		}
	}
	same, err := locale.ParseRange(t.Context(), "NL")
	if err != nil {
		t.Fatal(err)
	}
	other, err := locale.ParseRange(t.Context(), "*")
	if err != nil {
		t.Fatal(err)
	}
	if !wanted.Equal(same) || wanted.Equal(other) || wanted.Equal(nil) {
		t.Errorf("the range %s is equal to %s: %v, and to %s: %v", wanted, same, wanted.Equal(same), other, wanted.Equal(other))
	}
}

func TestWhatIsClosedIsRefused(t *testing.T) {
	dutch := tag(t, "nl")
	wanted, err := locale.RangeOf(t.Context(), dutch)
	if err != nil {
		t.Fatal(err)
	}
	accepted, err := locale.ReadAcceptLanguage(t.Context(), "nl, en;q=0.5")
	if err != nil {
		t.Fatal(err)
	}
	accepted.Close()
	wanted.Close()
	dutch.Close()
	available := []*locale.Tag{tag(t, "nl")}
	for name, call := range map[string]func() error{
		"the parts":         func() error { _, err := dutch.Parts(t.Context()); return err },
		"the direction":     func() error { _, err := dutch.Direction(t.Context()); return err },
		"the English name":  func() error { _, _, err := dutch.EnglishName(t.Context()); return err },
		"the canonical tag": func() error { _, err := dutch.Canonical(t.Context()); return err },
		"the addressing":    func() error { _, err := dutch.Addressing(t.Context()); return err },
		"the marks":         func() error { _, err := dutch.AddressMarks(t.Context(), "je"); return err },
		"the spelling":      func() error { _, err := dutch.Spelled(t.Context(), locale.POSIX); return err },
		"the range":         func() error { _, err := locale.RangeOf(t.Context(), dutch); return err },
		"a match":           func() error { _, err := wanted.Matches(t.Context(), available[0]); return err },
		"the ranges":        func() error { _, err := accepted.Ranges(t.Context()); return err },
		"a lookup":          func() error { _, err := accepted.Lookup(t.Context(), available); return err },
	} {
		if err := call(); !errors.Is(err, lunarlight.ErrRequest) {
			t.Errorf("%s of what is closed answers %v", name, err)
		}
	}
}

func TestACallGivenUpIsUnanswered(t *testing.T) {
	ctx, cancel := context.WithCancel(t.Context())
	cancel()
	available := []*locale.Tag{tag(t, "nl")}
	_, errAccepted := locale.ReadAcceptLanguage(ctx, "nl")
	_, errFiltered := locale.Filter(ctx, nil, available)
	_, errFallbacks := locale.Fallbacks(ctx, available)
	_, _, errSpelled := locale.ReadAnySpelled(ctx, "nl_BE")
	_, named, errNamed := locale.Named(ctx, "Dutch")
	if named {
		t.Error("a name asked of a call given up is a language's")
	}
	for name, err := range map[string]error{
		"a header": errAccepted, "a filter": errFiltered, "the fallbacks": errFallbacks, "a spelling": errSpelled, "a name": errNamed,
	} {
		if !errors.Is(err, lunarlight.ErrUnanswered) || !errors.Is(err, context.Canceled) {
			t.Errorf("%s given up answers %v", name, err)
		}
	}
}
