package redact_test

import (
	"strings"
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/redact"
	"github.com/nightworksio/lunarlight-go/secret"
)

// learnedValue is long enough to be removed by values of the shortest these take.
const learnedValue = "tok_gH5gH5gH5gH5gH5gH5gH5gH5gH5gH5gH5gH5"

// redactedAfter is what values set by set redact learnedValue as, once it is
// held until a time long past.
func redactedAfter(t *testing.T, set func(*redact.Learned) (*redact.Learned, error)) string {
	t.Helper()
	learned, err := redact.NewLearned(t.Context(), 8)
	if err != nil {
		t.Fatal(err)
	}
	if learned, err = set(learned); err != nil {
		t.Fatal(err)
	}
	if err := learned.KeepUntil(t.Context(), secret.New(learnedValue), time.Unix(0, 0)); err != nil {
		t.Fatal(err)
	}
	redactor, err := learned.Redactor(t.Context())
	if err != nil {
		t.Fatal(err)
	}
	said, err := redactor.Text(t.Context(), learnedValue, nil)
	if err != nil {
		t.Fatal(err)
	}
	return said
}

func TestValuesAreLetGoByTheSystemsClockByDefault(t *testing.T) {
	same := func(l *redact.Learned) (*redact.Learned, error) { return l, nil }
	if said := redactedAfter(t, same); said != learnedValue {
		t.Errorf("a value long past is still removed: %q", said)
	}
}

func TestValuesHeldForGoodAreNeverLetGo(t *testing.T) {
	held := func(l *redact.Learned) (*redact.Learned, error) { return l.ForGood(t.Context()) }
	if said := redactedAfter(t, held); said != "[REDACTED]" {
		t.Errorf("a value held for good is let go: %q", said)
	}
}

func TestForGoodIsSharedByTheValuesMadeOfIt(t *testing.T) {
	// The clock is turned off on the values a setting answered, and the
	// values it was set on read the same.
	shared := func(l *redact.Learned) (*redact.Learned, error) {
		margin, err := l.Margin(t.Context(), 0)
		if err != nil {
			return nil, err
		}
		_, err = margin.ForGood(t.Context())
		return l, err
	}
	if said := redactedAfter(t, shared); said != "[REDACTED]" {
		t.Errorf("a clock turned off on one is read by the other: %q", said)
	}
}

func TestATimedClockReplacesTheDefault(t *testing.T) {
	early := func(l *redact.Learned) (*redact.Learned, error) {
		return l.Timed(t.Context(), func() time.Time { return time.Unix(0, 0) })
	}
	if said := redactedAfter(t, early); said != "[REDACTED]" {
		t.Errorf("a value is let go before its time by the given clock: %q", said)
	}
}

// How the values are held is set before the first is learned: a setting after
// that would say nothing of those held already.
func TestASettingIsRefusedOnceAValueIsLearned(t *testing.T) {
	for name, set := range map[string]func(*redact.Learned) (*redact.Learned, error){
		"timed": func(l *redact.Learned) (*redact.Learned, error) {
			return l.Timed(t.Context(), func() time.Time { return time.Unix(0, 0) })
		},
		"for good":     func(l *redact.Learned) (*redact.Learned, error) { return l.ForGood(t.Context()) },
		"margin":       func(l *redact.Learned) (*redact.Learned, error) { return l.Margin(t.Context(), time.Minute) },
		"retained":     func(l *redact.Learned) (*redact.Learned, error) { return l.Retained(t.Context(), time.Minute) },
		"crowded past": func(l *redact.Learned) (*redact.Learned, error) { return l.CrowdedPast(t.Context(), 2) },
		"spelled":      func(l *redact.Learned) (*redact.Learned, error) { return l.Spelled(t.Context()) },
	} {
		learned, err := redact.NewLearned(t.Context(), 8)
		if err != nil {
			t.Fatal(err)
		}
		if learned, err = set(learned); err != nil {
			t.Fatalf("%s is refused before a value is learned: %v", name, err)
		}
		if err := learned.Keep(t.Context(), secret.New(learnedValue)); err != nil {
			t.Fatal(err)
		}
		if _, err := set(learned); err == nil || !strings.Contains(err.Error(), "set before the first is learned") {
			t.Errorf("%s is answered %v once a value is learned", name, err)
		}
	}
}

// A margin below none would let a value go before it expires.
func TestALengthOfTimeBelowNoneIsRefused(t *testing.T) {
	learned, err := redact.NewLearned(t.Context(), 8)
	if err != nil {
		t.Fatal(err)
	}
	for name, set := range map[string]func() (*redact.Learned, error){
		"margin":   func() (*redact.Learned, error) { return learned.Margin(t.Context(), -time.Second) },
		"retained": func() (*redact.Learned, error) { return learned.Retained(t.Context(), -time.Nanosecond) },
	} {
		if _, err := set(); err == nil || !strings.Contains(err.Error(), "the seconds are no duration") {
			t.Errorf("a %s below none is answered %v", name, err)
		}
	}
}

// The second of the two is so far that its microseconds are past what 64 bits
// hold.
func TestATimePastTheLastThereIsIsRefusedAndLetsNoValueGo(t *testing.T) {
	for _, past := range []time.Time{time.Unix(1_000_000_000_000, 0), time.Unix(1_000_000_000_000_000, 0)} {
		now := time.Unix(0, 0)
		learned, err := redact.NewLearned(t.Context(), 8)
		if err != nil {
			t.Fatal(err)
		}
		if learned, err = learned.Timed(t.Context(), func() time.Time { return now }); err != nil {
			t.Fatal(err)
		}
		if err := learned.KeepUntil(t.Context(), secret.New(learnedValue), past); err != nil {
			t.Fatal(err)
		}
		now = past
		if _, err := learned.Redactor(t.Context()); err == nil || !strings.Contains(err.Error(), "none a clock tells") {
			t.Errorf("the time %v is answered %v", past, err)
		}
		now = time.Unix(200_000_000_000, 0)
		redactor, err := learned.Redactor(t.Context())
		if err != nil {
			t.Fatal(err)
		}
		if said, err := redactor.Text(t.Context(), learnedValue, nil); err != nil || said != "[REDACTED]" {
			t.Errorf("a value that expires at %v is let go: %q, %v", past, said, err)
		}
	}
}
