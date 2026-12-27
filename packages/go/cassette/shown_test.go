package cassette_test

import (
	"encoding/json"
	"fmt"
	"log/slog"
	"testing"

	"github.com/nightworksio/lunarlight-go/cassette"
	"github.com/nightworksio/lunarlight-go/secret"
)

func TestARequestIsShownWithoutATokenGivenAsPlainText(t *testing.T) {
	request := cassette.Request{
		Method: "GET",
		URL:    secret.TextOf(secret.Plain("https://api.example/v1?token=given")),
		Body:   []byte("given"),
	}
	const shown = "GET https://api.example/v1?[REDACTED]"
	for _, verb := range []string{"%v", "%+v", "%#v", "%s", "%q", "%x"} {
		if printed := fmt.Sprintf(verb, request); printed != shown {
			t.Errorf("%s prints %s", verb, printed)
		}
	}
	if request.GoString() != shown {
		t.Errorf("it is shown to Go as %s", request.GoString())
	}
	if logged := request.LogValue(); !logged.Equal(slog.StringValue(shown)) {
		t.Errorf("it is logged as %s", logged)
	}
	var read string
	if written, err := json.Marshal(request); err != nil || json.Unmarshal(written, &read) != nil || read != shown {
		t.Errorf("it is written as %s, with %v", written, err)
	}
}
