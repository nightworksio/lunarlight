package egress_test

import (
	"encoding/json"
	"fmt"
	"log/slog"
	"testing"

	"github.com/nightworksio/lunarlight-go/egress"
	"github.com/nightworksio/lunarlight-go/secret"
)

// connection is what a policy is asked of or answers, as it is shown.
type connection interface {
	fmt.GoStringer
	slog.LogValuer
}

// shownAs fails where any printer of one writes anything but shown.
func shownAs(t *testing.T, one connection, shown string) {
	t.Helper()
	for _, verb := range []string{"%v", "%+v", "%#v", "%s", "%q", "%x"} {
		if printed := fmt.Sprintf(verb, one); printed != shown {
			t.Errorf("%s prints %s", verb, printed)
		}
	}
	if one.GoString() != shown {
		t.Errorf("it is shown to Go as %s", one.GoString())
	}
	if logged := one.LogValue(); !logged.Equal(slog.StringValue(shown)) {
		t.Errorf("it is logged as %s", logged)
	}
	var read string
	if written, err := json.Marshal(one); err != nil || json.Unmarshal(written, &read) != nil || read != shown {
		t.Errorf("it is written as %s, with %v", written, err)
	}
}

func TestAConnectionIsShownWithoutATicketGivenAsPlainText(t *testing.T) {
	url := secret.TextOf(secret.Plain("wss://api.example/live?ticket=given"))
	shownAs(t, egress.Handshake{URL: url}, "Handshake(wss://api.example/live?[REDACTED])")
	passed := egress.Passed{URL: url, Addresses: []string{"192.0.2.1", "192.0.2.2"}}
	shownAs(t, passed, "Passed(wss://api.example/live?[REDACTED], 192.0.2.1, 192.0.2.2)")
	shownAs(t, egress.Passed{Host: "api.example"}, "Passed(api.example)")
}
