package statement

import (
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

func TestEachFormatIsNamedAsItIsListed(t *testing.T) {
	names, err := Formats(t.Context())
	if err != nil || len(names) == 0 {
		t.Fatalf("the formats are %v: %v", names, err)
	}
	for _, name := range names {
		if format, err := Format(t.Context(), name); err != nil || format != name {
			t.Errorf("%s is the format %q: %v", name, format, err)
		}
	}
	if format, err := Format(t.Context(), "none there is"); !errors.Is(err, lunarlight.ErrRequest) || format != "" {
		t.Errorf("a format there is not is %q: %v", format, err)
	}
}

func TestOptionsAreShownAsTheyAreRead(t *testing.T) {
	made, err := NewOptions(t.Context(), 2026, nil, "")
	if err != nil {
		t.Fatal(err)
	}
	for want, options := range map[string]Options{`Options({"year":2026})`: made, `Options({"year":0})`: {}} {
		if options.String() != want {
			t.Errorf("the options are shown as %s, and not %s", options, want)
		}
	}
}

func TestAFileThatCannotBeReadIsTypedAndAnyOtherFailureIsNot(t *testing.T) {
	said := lunarlight.NewError("malformed", "line 2", nil)
	var refused *UnreadableError
	if !errors.As(raised(said), &refused) || refused.Kind() != "malformed" || refused.Error() != "line 2" || !errors.Is(refused, said) {
		t.Errorf("a file that cannot be read is answered as %v", raised(said))
	}
	for _, failed := range []error{errors.New("plain"), lunarlight.NewError(lunarlight.Fault, "fault", nil)} {
		if raised(failed) != failed {
			t.Errorf("%v is answered as %v", failed, raised(failed))
		}
	}
}
