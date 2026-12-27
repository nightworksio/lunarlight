package webhook_test

import (
	"encoding/json"
	"fmt"
	"log/slog"
	"strings"
	"testing"

	"github.com/nightworksio/lunarlight-go/webhook"
)

// told is what a webhook's types are shown as.
type told interface {
	fmt.GoStringer
	slog.LogValuer
}

// shownAs fails where any printer of one writes anything but shown.
func shownAs(t *testing.T, one told, shown string) {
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
}

// writtenAs fails where one is written as JSON as anything but shown.
func writtenAs(t *testing.T, one any, shown string) {
	t.Helper()
	var read string
	if written, err := json.Marshal(one); err != nil || json.Unmarshal(written, &read) != nil || read != shown {
		t.Errorf("it is written as %s, with %v", written, err)
	}
}

func TestADeliveryIsShownWithoutWhatItsURLItsHeadersAndItsBodyHold(t *testing.T) {
	const url = "https://hooks.example/in?token=given"
	header := webhook.Header{Name: "X-Signature", Value: "given"}
	shownAs(t, header, "Header(X-Signature, 5 bytes)")
	kept, err := json.Marshal(header)
	if err != nil || !strings.Contains(string(kept), `"Value":"given"`) {
		t.Errorf("a header kept is %s, with %v", kept, err)
	}
	delivery := webhook.Delivery{
		Vendor: "twilio", Method: "POST", URL: url, Body: []byte("given"),
		Headers: []webhook.Header{header, {Name: "Date", Value: "today"}},
	}
	const sent = "twilio, POST https://hooks.example/in?[REDACTED], 5 bytes"
	shownAs(t, delivery, "Delivery("+sent+", [X-Signature Date])")
	writtenAs(t, delivery, "Delivery("+sent+", [X-Signature Date])")
	shownAs(t, webhook.Delivery{}, "Delivery(0 bytes, [])")
	signing := webhook.Signing{Vendor: "twilio", Method: "POST", URL: url, Body: []byte("given")}
	shownAs(t, signing, "Signing("+sent+")")
	writtenAs(t, signing, "Signing("+sent+")")
}
