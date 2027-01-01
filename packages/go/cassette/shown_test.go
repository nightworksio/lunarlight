package cassette_test

import (
	"encoding/json"
	"fmt"
	"log/slog"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/cassette"
	"github.com/nightworksio/lunarlight-go/secret"
)

// printed is what shows itself as one text, however it is asked.
type printed interface {
	fmt.GoStringer
	slog.LogValuer
}

// shownAs fails where any printer of one writes anything but shown.
func shownAs(t *testing.T, one printed, shown string) {
	t.Helper()
	for _, verb := range []string{"%v", "%+v", "%#v", "%s", "%q", "%x"} {
		if written := fmt.Sprintf(verb, one); written != shown {
			t.Errorf("%s prints %s", verb, written)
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

func TestARequestIsShownWithoutATokenGivenAsPlainText(t *testing.T) {
	request := cassette.Request{
		Method: "GET",
		URL:    secret.TextOf(secret.Plain("https://api.example/v1?token=given")),
		Body:   []byte("given"),
	}
	shownAs(t, request, "GET https://api.example/v1?[REDACTED]")
}

func TestAResponseIsShownWithoutItsHeadersAndItsBody(t *testing.T) {
	cookie := []lunarlight.Header{{Name: "set-cookie", Value: "sid=given"}}
	for shown, response := range map[string]cassette.Response{
		"Response(200, 5 bytes)":                  {Status: 200, Headers: cookie, Body: []byte("given"), Kept: true},
		"Response(201, 2 bytes)":                  {Status: 201, Body: []byte("ok")},
		"Response(204, 0 bytes)":                  {Status: 204, Kept: true},
		"Response(304, a body that was not kept)": {Status: 304, Headers: cookie},
	} {
		shownAs(t, response, shown)
	}
}
