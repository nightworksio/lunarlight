package lunarlight

import (
	"encoding/json"
	"fmt"
	"log/slog"
	"testing"
)

func TestAHeaderIsShownByItsNameAndTheLengthOfItsValue(t *testing.T) {
	header := Header{Name: "X-Signature", Value: "given"}
	const shown = "Header(X-Signature, 5 bytes)"
	for _, verb := range []string{"%v", "%+v", "%#v", "%s", "%q", "%x"} {
		if printed := fmt.Sprintf(verb, header); printed != shown {
			t.Errorf("%s prints %s", verb, printed)
		}
	}
	if header.GoString() != shown {
		t.Errorf("it is shown to Go as %s", header.GoString())
	}
	if logged := header.LogValue(); !logged.Equal(slog.StringValue(shown)) {
		t.Errorf("it is logged as %s", logged)
	}
	if listed := fmt.Sprint([]Header{header}); listed != "["+shown+"]" {
		t.Errorf("a list of it is shown as %s", listed)
	}
	if kept, err := json.Marshal(header); err != nil || string(kept) != `{"Name":"X-Signature","Value":"given"}` {
		t.Errorf("it is kept as %s, with %v", kept, err)
	}
}
