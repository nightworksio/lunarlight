package cassette_test

import (
	"context"
	"errors"
	"strings"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/cassette"
	"github.com/nightworksio/lunarlight-go/secret"
)

// bearer is a credential a recorder sends and must not hand over.
const bearer = "not-a-real-token-made-for-this-test"

// signed is a request that carries bearer in a header.
func signed() cassette.Request {
	return cassette.Request{
		Method: "GET",
		URL:    secret.TextOf(secret.Plain("https://api.example/v1/notes")),
		Headers: []secret.Header{{
			Name:  "authorization",
			Value: secret.TextOf(secret.Plain("Bearer ")).AndSecret(secret.NewNamed("API_TOKEN", bearer)),
		}},
	}
}

func TestARecorderSendsThroughTheClientAndHandsOverNoCredential(t *testing.T) {
	var sent []cassette.Request
	client := func(_ context.Context, request cassette.Request) (cassette.Response, error) {
		sent = append(sent, request)
		return cassette.Response{Status: 200, Headers: []lunarlight.Header{{Name: "content-type", Value: "text/plain"}}, Body: []byte("ok"), Kept: true}, nil
	}
	clock := func() time.Time { return time.Date(2026, 12, 14, 9, 0, 0, 0, time.UTC) }
	recorder, err := cassette.NewRecorder(t.Context(), cassette.Recording{Naming: true}, client, clock)
	if err != nil {
		t.Fatal(err)
	}
	defer recorder.Close()
	response, err := recorder.Send(t.Context(), signed())
	if err != nil || response.Status != 200 || string(response.Body) != "ok" {
		t.Fatalf("the recorder answers %+v, %v", response, err)
	}
	if len(sent) != 1 || sent[0].Headers[0].Value.Expose() != "Bearer "+bearer {
		t.Fatalf("the client is handed %d requests", len(sent))
	}
	recorded, err := recorder.Cassette(t.Context())
	if err != nil {
		t.Fatal(err)
	}
	defer recorded.Close()
	written, err := recorded.Written(t.Context())
	if err != nil {
		t.Fatal(err)
	}
	if strings.Contains(written, bearer) || !strings.Contains(written, "[REDACTED:API_TOKEN]") {
		t.Fatalf("the recording is written as %s", written)
	}
	if !strings.Contains(written, "2026-12-14T09:00:00Z") {
		t.Fatalf("the recording is not dated by the clock: %s", written)
	}
}

func TestARequestTheClientLeavesUnansweredIsRecordedSo(t *testing.T) {
	client := func(context.Context, cassette.Request) (cassette.Response, error) {
		return cassette.Response{}, cassette.NewUnanswered("timed_out")
	}
	recorder, err := cassette.NewRecorder(t.Context(), cassette.Recording{}, client, nil)
	if err != nil {
		t.Fatal(err)
	}
	defer recorder.Close()
	_, err = recorder.Send(t.Context(), signed())
	var went *cassette.UnansweredError
	if !errors.As(err, &went) || went.Kind() != "timed_out" {
		t.Fatalf("the recorder answers %v", err)
	}
}

func TestAClientsOwnErrorGivesTheSendUp(t *testing.T) {
	broke := errors.New("the client broke")
	recorder, err := cassette.NewRecorder(t.Context(), cassette.Recording{}, func(context.Context, cassette.Request) (cassette.Response, error) {
		return cassette.Response{}, broke
	}, nil)
	if err != nil {
		t.Fatal(err)
	}
	defer recorder.Close()
	if _, err := recorder.Send(t.Context(), signed()); !errors.Is(err, broke) {
		t.Fatalf("the recorder answers %v", err)
	}
}

func TestTheClientIsHandedTheContextOfTheSend(t *testing.T) {
	type key struct{}
	ctx := context.WithValue(t.Context(), key{}, "the send's")
	var handed any
	client := func(asked context.Context, _ cassette.Request) (cassette.Response, error) {
		handed = asked.Value(key{})
		return cassette.Response{Status: 204, Kept: true}, nil
	}
	recorder, err := cassette.NewRecorder(ctx, cassette.Recording{}, client, nil)
	if err != nil {
		t.Fatal(err)
	}
	defer recorder.Close()
	if _, err := recorder.Send(ctx, signed()); err != nil || handed != "the send's" {
		t.Fatalf("the client is handed %v, and the send answers %v", handed, err)
	}
}
