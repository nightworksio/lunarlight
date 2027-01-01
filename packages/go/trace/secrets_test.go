package trace_test

import (
	"bytes"
	"context"
	"encoding/gob"
	"encoding/json"
	"errors"
	"fmt"
	"log/slog"
	"strings"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/trace"
)

// Nothing prints a collector's address or its headers: an endpoint and an
// export show their host alone, however fmt, encoding/json or gob is asked
// to write them, and the export hands the address and each header back as
// secrets that its Expose alone reads.

// token is what the address's query and a header carry, which nothing may
// show.
const token = "hunter2-token-made-for-this-test"

// password is the address's password, which nothing may show.
const password = "pass-made-for-this-test"

// host is the collector's host, the one part of its address that is shown.
const host = "collector.example"

// address is the collector's address, with a user and a password and a
// token in its query.
const address = "https://user:" + password + "@" + host + ":4318/v1/traces?token=" + token

// shownEvery is v as fmt and encoding/json write it, in every way a
// caller might.
func shownEvery(v any) []string {
	written, _ := json.Marshal(v)
	return []string{
		fmt.Sprint(v), fmt.Sprintf("%v", v), fmt.Sprintf("%+v", v), fmt.Sprintf("%#v", v),
		fmt.Sprintf("%s", v), fmt.Sprintf("%q", v), fmt.Sprintf("%x", v),
		fmt.Sprintf("%v", []any{v}), fmt.Sprintf("%#v", []any{v}), string(written),
	}
}

// heldBack fails t where any of shown carries what nothing may show.
func heldBack(t *testing.T, what string, shown []string) {
	t.Helper()
	for _, one := range shown {
		for _, hidden := range []string{token, password, "user:"} {
			if strings.Contains(one, hidden) {
				t.Errorf("%s is shown as %q", what, one)
			}
		}
	}
}

// exposed is the value of the header called name, and nothing where there is none.
func exposed(headers []secret.Header, name string) string {
	for _, header := range headers {
		if header.Name == name {
			return header.Value.Expose()
		}
	}
	return ""
}

func TestAnEndpointAndAnExportShowTheirHostAlone(t *testing.T) {
	endpoint, err := trace.JSONEndpoint(context.Background(),
		secret.New(address),
		trace.SecretHeader{Name: "authorization", Value: secret.New("Bearer " + token)},
	)
	if err != nil {
		t.Fatal(err)
	}
	defer endpoint.Close()
	if endpoint.Host() != host {
		t.Fatalf("the endpoint's host is %q", endpoint.Host())
	}
	heldBack(t, "the endpoint", shownEvery(endpoint))
	if shown := fmt.Sprint(endpoint); !strings.Contains(shown, host) {
		t.Errorf("the endpoint is shown as %q, without its host", shown)
	}

	tracer, err := trace.NewTracer(context.Background(), "notes", endpoint, redactor(), trace.Options{})
	if err != nil {
		t.Fatal(err)
	}
	defer tracer.Close()
	span, err := tracer.Begin(context.Background(), "GET /notes", trace.Server, nil)
	if err != nil || span == nil {
		t.Fatalf("no span was begun: %v", err)
	}
	if err := span.End(context.Background()); err != nil {
		t.Fatal(err)
	}
	export, err := tracer.Take(context.Background())
	if err != nil || export == nil {
		t.Fatalf("nothing was taken: %v", err)
	}
	heldBack(t, "the export", shownEvery(export))
	heldBack(t, "the export's address", shownEvery(export.URL()))
	heldBack(t, "the export's headers", shownEvery(export.Headers()))
	heldBack(t, "the tracer", shownEvery(tracer))
	if export.Host() != host || export.Records() != 1 || export.Signal() != trace.Traces {
		t.Fatalf("the export is %v", export)
	}
	if export.URL().Expose() != address {
		t.Error("the export's address is not the endpoint's")
	}
	if exposed(export.Headers(), "authorization") != "Bearer "+token {
		t.Error("the export's authorization is not the endpoint's")
	}
	for name, held := range map[string]any{"the endpoint": endpoint, "the export": export} {
		var out bytes.Buffer
		if err := gob.NewEncoder(&out).Encode(held); err == nil {
			t.Errorf("%s is encoded by gob", name)
		}
	}
}

func TestAnEndpointASecretMayNotGoToSaysWhichSecretAndWhichHost(t *testing.T) {
	elsewhere, err := secret.NewNamed("COLLECTOR_KEY", "Bearer "+token).OnlyTo(t.Context(), "other.example")
	if err != nil {
		t.Fatal(err)
	}
	_, err = trace.JSONEndpoint(t.Context(), secret.New(address), trace.SecretHeader{Name: "authorization", Value: elsewhere})
	var refused *trace.MisdirectedError
	var why *secret.Misdirected
	var said *lunarlight.Error
	if !errors.As(err, &refused) || !errors.As(err, &why) || !errors.As(err, &said) {
		t.Fatalf("the endpoint is refused with %v", err)
	}
	name, _ := why.Secret()
	to, _ := why.Host()
	if refused.Kind() != "misdirected" || why.Reason() != secret.Unlisted || name != "COLLECTOR_KEY" || to != host {
		t.Errorf("the endpoint is refused as %s, %s, of %s to %s", refused.Kind(), why.Reason(), name, to)
	}
	if refused.Error() != why.Error() || said.Error() != why.Error() {
		t.Errorf("the endpoint is refused in the words %q, and the secret in %q", refused, why)
	}
	heldBack(t, "the refusal", []string{err.Error()})
}

func TestACollectorsAnswerIsShownByItsStatusAndTheLengthOfItsBody(t *testing.T) {
	sent := trace.Sent{Status: 401, Headers: []lunarlight.Header{{Name: "set-cookie", Value: token}}, Body: []byte("no " + token)}
	const shown = "Sent(401, 35 bytes)"
	for place, one := range shownEvery(sent)[:7] {
		if one != shown {
			t.Errorf("the answer is shown as %q, asked the way at %d", one, place)
		}
	}
	heldBack(t, "the answer", shownEvery(sent))
	if sent.GoString() != shown || !sent.LogValue().Equal(slog.StringValue(shown)) {
		t.Errorf("the answer is shown to Go as %q, and logged as %v", sent.GoString(), sent.LogValue())
	}
}

// Go's own client sends the export, and may be led elsewhere by its answer.
func TestAnExportHandsItsSecretsOverUnderTheirNamesAndBoundToTheirHosts(t *testing.T) {
	url, err := secret.NewNamed("COLLECTOR_URL", address).OnlyTo(context.Background(), host)
	if err != nil {
		t.Fatal(err)
	}
	hosts, err := secret.NewBound(context.Background(), host, "cdn.example")
	if err != nil {
		t.Fatal(err)
	}
	key := secret.NewNamed("COLLECTOR_KEY", "Bearer "+token).BoundTo(hosts.OverPlain())
	endpoint, err := trace.JSONEndpoint(context.Background(), url, trace.SecretHeader{Name: "authorization", Value: key})
	if err != nil {
		t.Fatal(err)
	}
	defer endpoint.Close()
	tracer, err := trace.NewTracer(context.Background(), "notes", endpoint, redactor(), trace.Options{})
	if err != nil {
		t.Fatal(err)
	}
	defer tracer.Close()
	span, err := tracer.Begin(context.Background(), "GET /notes", trace.Server, nil)
	if err != nil || span == nil {
		t.Fatalf("no span was begun: %v", err)
	}
	if err := span.End(context.Background()); err != nil {
		t.Fatal(err)
	}
	export, err := tracer.Take(context.Background())
	if err != nil || export == nil {
		t.Fatalf("nothing was taken: %v", err)
	}
	sameSecret(t, "address", url, export.URL())
	for _, header := range export.Headers() {
		if header.Name == "authorization" {
			sameSecret(t, "authorization", key, header.Value.Secrets()[0])
		}
	}
}

// sameSecret fails t where handed is not given, by its value, its name and
// the hosts it is bound to.
func sameSecret(t *testing.T, what string, given, handed secret.Secret) {
	t.Helper()
	name, _ := given.Name()
	if other, named := handed.Name(); !named || other != name {
		t.Errorf("the export's %s is named %q", what, other)
	}
	bound, _ := given.Bound()
	if other, tied := handed.Bound(); !tied || !other.Equal(bound) {
		t.Errorf("the export's %s is %v", what, other)
	}
	if handed.Expose() != given.Expose() {
		t.Errorf("the export's %s has another value", what)
	}
}
