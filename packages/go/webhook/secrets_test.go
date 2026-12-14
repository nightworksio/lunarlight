package webhook_test

import (
	"bytes"
	"encoding/gob"
	"encoding/json"
	"fmt"
	"strings"
	"testing"

	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/webhook"
)

// Nothing prints a key: a Key and a PrivateKey are shown as the secret
// they were made from, and gob refuses them.

// value is what each key holds, which nothing may show.
const value = "not-a-real-key-made-for-this-test"

func TestAKeyIsShownAsItsRedaction(t *testing.T) {
	for name, key := range map[string]any{
		"shared":  webhook.NewKeyWithID(secret.New(value), "2026"),
		"named":   webhook.NewKey(secret.NewNamed("STRIPE", value)),
		"private": webhook.NewPrivateKeyWithID(secret.New(value), "kid"),
	} {
		written, _ := json.Marshal(key)
		for _, shown := range []string{
			fmt.Sprint(key), fmt.Sprintf("%v", key), fmt.Sprintf("%+v", key), fmt.Sprintf("%#v", key),
			fmt.Sprintf("%v", []any{key}), fmt.Sprintf("%60v", key), fmt.Sprintf("%x", key), string(written),
		} {
			if strings.Contains(shown, value) || !strings.Contains(shown, "[REDACTED") {
				t.Errorf("%s is shown as %q", name, shown)
			}
		}
		var out bytes.Buffer
		if err := gob.NewEncoder(&out).Encode(key); err == nil {
			t.Errorf("%s is encoded by gob", name)
		}
	}
}

func TestAKeyKeepsItsID(t *testing.T) {
	if id, ok := webhook.NewKeyWithID(secret.New(value), "2026").ID(); !ok || id != "2026" {
		t.Fatal("a key loses its id")
	}
	if _, ok := webhook.NewPrivateKey(secret.New(value)).ID(); ok {
		t.Fatal("a key with no id has one")
	}
}
