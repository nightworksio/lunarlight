package lend_test

import (
	"bytes"
	"math"
	"slices"
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// What the engine hands back as a list is every secret of it, and no more.
func TestEverySecretOfAListIsTakenInItsOrder(t *testing.T) {
	spelled, err := native.Run(t.Context(), "redact", func(f *native.Frame) ([]string, error) {
		if _, err := f.Call("lunarlight_redact_spellings", lend.Secret(f, secret.New("a b")), f.Bool(false), f.OutHandle()); err != nil {
			return nil, err
		}
		return lend.Taken(f)
	})
	if want := []string{"a b", "YSBi"}; err != nil || !slices.Equal(spelled, want) {
		t.Errorf("the spellings of a value are %q, with %v", spelled, err)
	}
}

// drawn is a session's id and the key it is kept under, drawn from random,
// with how many secrets the engine handed over.
func drawn(t *testing.T, random []byte) (id, key string, count int, err error) {
	t.Helper()
	var read struct {
		Key string `json:"key"`
	}
	id, err = native.Run(t.Context(), "session", func(f *native.Frame) (string, error) {
		named := func(handed []string) (string, error) {
			count = len(handed)
			return native.At(handed, 0)
		}
		return lend.Drawn(f, "lunarlight_session_draw", &read, named, f.Bytes(random))
	})
	return id, read.Key, count, err
}

// The JSON beside a secret the engine makes is read, and the secret taken.
func TestWhatTheEngineDrawsIsTakenWithTheJSONBesideIt(t *testing.T) {
	id, key, count, err := drawn(t, bytes.Repeat([]byte{7}, 32))
	if err != nil || id == "" || key == "" || count != 1 {
		t.Errorf("an id of %d bytes and a key of %d are drawn among %d secrets, with %v", len(id), len(key), count, err)
	}
	if id, key, count, err := drawn(t, nil); err == nil || id != "" || key != "" || count != 0 {
		t.Errorf("an id of %d bytes and a key of %d are drawn from nothing among %d secrets, with %v", len(id), len(key), count, err)
	}
}

// The last is so far that its microseconds are past what 64 bits hold.
func TestAnInstantIsItsMillisecondsAndOnePastTheYear9999IsPastEveryOne(t *testing.T) {
	for _, each := range []struct {
		moment time.Time
		want   float64
	}{
		{time.Unix(0, 1_500_999), 1.5},
		{time.Unix(-1, 0), -1000},
		{time.Date(9999, time.December, 31, 23, 59, 59, 0, time.UTC), 253_402_300_799_000},
		{time.Date(10_000, time.January, 1, 0, 0, 0, 0, time.UTC), math.Inf(1)},
		{time.Unix(1_000_000_000_000_000, 0), math.Inf(1)},
	} {
		if got := lend.Millis(each.moment); got != each.want {
			t.Errorf("%v is %v milliseconds, and %v was wanted", each.moment, got, each.want)
		}
	}
}
