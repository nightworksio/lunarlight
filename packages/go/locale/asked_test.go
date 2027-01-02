package locale

import (
	"errors"
	"slices"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

func TestEachTextIsReadUpToTheFirstThatCannotBe(t *testing.T) {
	refused := errors.New("refused")
	read := func(text string) (int, error) {
		if text == "" {
			return 0, refused
		}
		return len(text), nil
	}
	if made, err := each([]string{"a", "bcd"}, read); err != nil || !slices.Equal(made, []int{1, 3}) {
		t.Errorf("each text is read as %v: %v", made, err)
	}
	if made, err := each([]string{"a", "", "bcd"}, read); err != refused || made != nil {
		t.Errorf("a text that cannot be read is read as %v: %v", made, err)
	}
}

func TestATagThatIsRefusedIsTypedAndAnyOtherFailureIsNot(t *testing.T) {
	said := lunarlight.NewError("unregistered", "there is no such language", map[string]any{"subtag": "qq"})
	var refused *TagError
	if !errors.As(raised(said), &refused) || refused.Kind() != "unregistered" || refused.Subtag != "qq" ||
		refused.Error() != "there is no such language" || !errors.Is(refused, said) {
		t.Errorf("a refusal is answered as %v", raised(said))
	}
	for _, failed := range []error{errors.New("plain"), lunarlight.NewError(lunarlight.Fault, "fault", nil)} {
		if raised(failed) != failed {
			t.Errorf("%v is answered as %v", failed, raised(failed))
		}
	}
}
