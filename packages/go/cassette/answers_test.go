package cassette

import (
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

func TestABodyThatCannotBeReadIsNoneThatWasNotKept(t *testing.T) {
	read := func(answer string) (Response, error) {
		var said response
		if err := native.Unmarshal([]byte(answer), &said); err != nil {
			return Response{}, err
		}
		return said.read()
	}
	for body, kept := range map[string]bool{`null`: false, `{"text":""}`: true, `{"base64":"YQ=="}`: true} {
		answered, err := read(`{"status":200,"headers":[],"body":` + body + `}`)
		if err != nil || answered.Kept != kept {
			t.Errorf("%s is kept: %v, with %v", body, answered.Kept, err)
		}
	}
	for _, answer := range []string{
		`{"status":200,"headers":[]}`, `{"status":200,"headers":[],"body":{}}`,
		`{"status":200,"headers":[],"body":{"base64":"*"}}`, `{"status":200,"headers":null,"body":null}`,
	} {
		if _, err := read(answer); !errors.Is(err, lunarlight.ErrFault) {
			t.Errorf("%s is read, with %v", answer, err)
		}
	}
}
