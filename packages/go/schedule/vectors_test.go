package schedule_test

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"testing"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/schedule"
)

// Every vector of vectors/schedule/, answered through this package as the
// bridge's own runner answers it, each zone by its name in the database the
// engine carries.

// text is what given holds under name, as a text.
func text(given map[string]any, name string) string {
	held, _ := vectors.Text(given[name])
	return held
}

// whole is what given holds under name, as a whole number.
func whole(given map[string]any, name string) int64 {
	held, _ := vectors.Int(given[name])
	return held
}

// zoned is a case of a zone answered.
func zoned(kind string, given map[string]any) (any, error) {
	zone, err := schedule.NamedZone(context.Background(), text(given, "zone"))
	if err != nil {
		return nil, err
	}
	defer zone.Close()
	at, _ := vectors.Texts(given["at"])
	switch kind {
	case "fires":
		return zone.Fires(context.Background(), text(given, "cron"), text(given, "after"), whole(given, "count"))
	case "quiet":
		return zone.Quiet(context.Background(), text(given, "window"), at)
	case "weekly":
		return zone.Weekly(context.Background(), text(given, "window"), at)
	case "instant":
		instant, there, err := zone.Instant(context.Background(), text(given, "wall"), schedule.Gap(text(given, "gap")))
		if !there {
			return nil, err
		}
		return instant, err
	default:
		return nil, fmt.Errorf("%s is no kind of case of schedule", kind)
	}
}

// answer is the answer this package gives given, in the shape of its
// expect.
func answer(name string, given map[string]any) (any, error) {
	switch kind := strings.Split(name, "/")[0]; kind {
	case "cron":
		return schedule.ReadCron(context.Background(), text(given, "text"))
	case "interval":
		return schedule.Interval(context.Background(), whole(given, "minutes"), text(given, "after"), whole(given, "count"))
	default:
		return zoned(kind, given)
	}
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	vectors.AnswerEvery(t, vectors.Read(t, "schedule"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "schedule", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(one.Name, given)
		var refused *schedule.Error
		if errors.As(err, &refused) {
			told := map[string]any{"error": refused.Kind()}
			if field, ok := refused.Field(); ok {
				told["field"] = field
			}
			return expected, told, nil
		}
		return expected, map[string]any{"ok": answered}, err
	})
}
