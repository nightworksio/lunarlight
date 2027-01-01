package secret_test

import (
	"encoding/json"
	"fmt"
	"log/slog"
	"testing"

	"github.com/nightworksio/lunarlight-go/secret"
)

func TestAHeaderIsShownByItsNameAlone(t *testing.T) {
	const shown = "Header(authorization)"
	for what, given := range map[string]secret.Text{
		"a secret":     secret.TextOf(secret.Plain("Bearer "), secret.Of(secret.New(value))),
		"a plain text": secret.TextOf(secret.Plain("Bearer " + value)),
	} {
		header := secret.Header{Name: "authorization", Value: given}
		for _, verb := range []string{"%v", "%+v", "%#v", "%s", "%d"} {
			if printed := fmt.Sprintf(verb, header); printed != shown {
				t.Errorf("one of %s is printed by %s as %s", what, verb, printed)
			}
		}
		if header.GoString() != shown {
			t.Errorf("one of %s is shown to Go as %s", what, header.GoString())
		}
		if logged := header.LogValue(); !logged.Equal(slog.StringValue(shown)) {
			t.Errorf("one of %s is logged as %s", what, logged)
		}
		if written, err := json.Marshal(header); err != nil || string(written) != `"`+shown+`"` {
			t.Errorf("one of %s is written as %s, with %v", what, written, err)
		}
	}
}
