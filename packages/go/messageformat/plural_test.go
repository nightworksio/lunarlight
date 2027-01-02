package messageformat_test

import (
	"context"
	"errors"
	"maps"
	"slices"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/messageformat"
)

func TestAPluralFormsFieldIsWrittenCountedAndEvaluated(t *testing.T) {
	const field = "nplurals=2; plural=n != 1;"
	forms, err := messageformat.ParsePluralForms(t.Context(), field)
	if err != nil {
		t.Fatal(err)
	}
	if forms.String() != field {
		t.Errorf("the field is written %s", forms)
	}
	if count, err := forms.NPlurals(t.Context()); err != nil || count != 2 {
		t.Errorf("the language has %d forms: %v", count, err)
	}
	for count, want := range map[uint64]int{0: 1, 1: 0, 5: 1} {
		if value, err := forms.Evaluate(t.Context(), count); err != nil || value != uint64(want) {
			t.Errorf("the value for %d is %d: %v", count, value, err)
		}
		if form, err := forms.Form(t.Context(), count); err != nil || form != want {
			t.Errorf("the form for %d is %d: %v", count, form, err)
		}
	}
	forms.Close()
	if _, err := forms.NPlurals(t.Context()); !errors.Is(err, lunarlight.ErrRequest) {
		t.Errorf("a field that is closed answers %v", err)
	}
}

func TestAnExpressionWithNoValueIsToldAndTakesTheFirstForm(t *testing.T) {
	forms, err := messageformat.ParsePluralForms(t.Context(), "nplurals=2; plural=n / 0;")
	if err != nil {
		t.Fatal(err)
	}
	defer forms.Close()
	_, err = forms.Evaluate(t.Context(), 1)
	var refused *messageformat.UnevaluableError
	var said *lunarlight.Error
	if !errors.As(err, &refused) || refused.Kind() != "division_by_zero" || refused.Error() == "" || !errors.As(refused, &said) {
		t.Errorf("a count with no value is answered %v", err)
	}
	if form, err := forms.Form(t.Context(), 1); err != nil || form != 0 {
		t.Errorf("a count with no value takes the form %d: %v", form, err)
	}
}

func TestTheRulesOfALocaleNameItsCategories(t *testing.T) {
	rules, err := messageformat.Cardinal(t.Context(), "en")
	if err != nil {
		t.Fatal(err)
	}
	categories, err := rules.Categories(t.Context())
	if names := slices.Sorted(maps.Keys(categories)); err != nil || !slices.Equal(names, []string{"one", "other"}) {
		t.Errorf("English counts by %v: %v", names, err)
	}
	rules.Close()
	if _, err := rules.Category(t.Context(), "1"); !errors.Is(err, lunarlight.ErrRequest) {
		t.Errorf("rules that are closed answer %v", err)
	}
	ctx, cancel := context.WithCancel(t.Context())
	cancel()
	if rules, err := messageformat.Ordinal(ctx, "en"); !errors.Is(err, context.Canceled) || rules != nil {
		t.Errorf("rules given up are %v: %v", rules, err)
	}
}
