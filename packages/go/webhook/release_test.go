package webhook_test

import (
	"context"
	"encoding/base64"
	"errors"
	"slices"
	"strings"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/webhook"
)

// A delivery whose handling failed is released: the store forgets it, and
// its sender's next attempt is accepted. One that names no id asks
// nothing, and a store that fails to forget refuses as Unkept, which
// unwraps to what the store said.

// errUnreachable is what a store that cannot forget says.
var errUnreachable = errors.New("the store is not reachable")

// handedKey is the key of what a test hands a store through the context.
type handedKey struct{}

// forgetting is a store of the deliveries that were accepted, which keeps
// the ids it was asked to forget, and fails to forget where it is broken,
// and what each call's context carried under handedKey.
type forgetting struct {
	held     map[string]bool
	released []string
	broken   bool
	handed   []any
}

// Insert remembers id, and answers whether it is new.
func (s *forgetting) Insert(ctx context.Context, id string, _ time.Time) (bool, error) {
	s.handed = append(s.handed, ctx.Value(handedKey{}))
	if s.held[id] {
		return false, nil
	}
	s.held[id] = true
	return true, nil
}

// Release forgets id, where the store is not broken.
func (s *forgetting) Release(ctx context.Context, id string) error {
	s.handed = append(s.handed, ctx.Value(handedKey{}))
	if s.broken {
		return errUnreachable
	}
	s.released = append(s.released, id)
	delete(s.held, id)
	return nil
}

// at is when each delivery of these tests is signed and received.
var at = time.Date(2027, 1, 15, 8, 0, 0, 0, time.UTC)

// madeUpKey is Standard Webhooks' prefix before a key made up for these
// tests, which reads as what it is.
var madeUpKey = "whsec_" + base64.StdEncoding.EncodeToString([]byte("not a real key, made for these tests"))

// signedAndVerified is a delivery of Standard Webhooks signed with the id
// given, and verified.
func signedAndVerified(t *testing.T, id string) *webhook.Verified {
	t.Helper()
	key := webhook.NewKey(secret.New(madeUpKey))
	body := []byte(`{"event":"order.paid"}`)
	written, err := webhook.Sign(t.Context(), webhook.Signing{Body: body, Key: key, At: at, Vendor: "standard_webhooks", ID: id})
	if err != nil {
		t.Fatal(err)
	}
	verified, err := webhook.Verify(t.Context(), webhook.Delivery{Body: body, Headers: written, Keys: []webhook.Key{key}, Clock: stopped(at), Vendor: "standard_webhooks"})
	if err != nil {
		t.Fatal(err)
	}
	return verified
}

func TestAReleasedDeliveryIsAcceptedAgain(t *testing.T) {
	store := &forgetting{held: map[string]bool{}}
	verified := signedAndVerified(t, "msg_1")
	if _, err := verified.Once(t.Context(), store, at); err != nil {
		t.Fatal(err)
	}
	var refused *webhook.RefusedError
	if _, err := verified.Once(t.Context(), store, at); !errors.As(err, &refused) || refused.Reason != webhook.Replayed {
		t.Fatalf("a delivery accepted already is %v", err)
	}
	if err := verified.Release(t.Context(), store); err != nil {
		t.Fatal(err)
	}
	id, _ := verified.ID()
	if !strings.HasSuffix(id, "msg_1") || !slices.Equal(store.released, []string{id}) {
		t.Fatalf("the store was asked to forget %v", store.released)
	}
	if _, err := verified.Once(t.Context(), store, at); err != nil {
		t.Fatalf("a released delivery is %v", err)
	}
}

func TestAStoreThatFailsToForgetRefusesAsUnkept(t *testing.T) {
	err := signedAndVerified(t, "msg_2").Release(t.Context(), &forgetting{held: map[string]bool{}, broken: true})
	var refused *webhook.RefusedError
	if !errors.As(err, &refused) || refused.Reason != webhook.Unkept {
		t.Fatalf("a store that fails to forget is %v", err)
	}
	if !errors.Is(err, errUnreachable) {
		t.Fatalf("the refusal %v does not unwrap to what the store said", err)
	}
}

func TestADeliveryThatNamesNoIDAsksTheStoreNothing(t *testing.T) {
	token := "a-token-made-for-this-test"
	verified, err := webhook.Verify(t.Context(), webhook.Delivery{
		Body: []byte(`{}`), Headers: []lunarlight.Header{{Name: "X-Gitlab-Token", Value: token}},
		Keys: []webhook.Key{webhook.NewKey(secret.New(token))}, Clock: stopped(at), Vendor: "gitlab_token",
	})
	if err != nil {
		t.Fatal(err)
	}
	if _, ok := verified.ID(); ok {
		t.Fatal("a presented token names an id")
	}
	store := &forgetting{held: map[string]bool{}, broken: true}
	if err := verified.Release(t.Context(), store); err != nil {
		t.Fatalf("a delivery that names no id is %v", err)
	}
}

func TestTheStoreIsHandedTheContextOfTheCallThatAsksIt(t *testing.T) {
	ctx := context.WithValue(t.Context(), handedKey{}, "the call's")
	store := &forgetting{held: map[string]bool{}}
	verified := signedAndVerified(t, "msg_3")
	if _, err := verified.Once(ctx, store, at); err != nil {
		t.Fatal(err)
	}
	if err := verified.Release(ctx, store); err != nil {
		t.Fatal(err)
	}
	if !slices.Equal(store.handed, []any{"the call's", "the call's"}) {
		t.Fatalf("the store is handed %v", store.handed)
	}
}
