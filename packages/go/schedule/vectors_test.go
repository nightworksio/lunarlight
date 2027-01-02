package schedule_test

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"testing"
	"time"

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

// moment is the instant written is in RFC 3339. A year before 0 is written in
// six digits behind a minus, which the time package does not read: it is read
// as the year after 0, and placed as far before it.
func moment(written string) (time.Time, error) {
	later, before := strings.CutPrefix(written, "-00")
	read, err := time.Parse(time.RFC3339Nano, later)
	if err != nil || !before {
		return read, err
	}
	return read.AddDate(-2*read.Year(), 0, 0), nil
}

// shown is at as a vector writes it, the year before 0 as [moment] reads one.
func shown(at time.Time) string {
	if at.Year() >= 0 {
		return at.Format(time.RFC3339Nano)
	}
	return fmt.Sprintf("-%06d", -at.Year()) + at.Format("-01-02T15:04:05Z07:00")
}

// fired is fires as a vector writes them.
func fired(fires []time.Time, err error) (any, error) {
	written := make([]string, 0, len(fires))
	for _, fire := range fires {
		written = append(written, shown(fire))
	}
	return written, err
}

// moments is the instants given asks a window about.
func moments(given map[string]any) ([]time.Time, error) {
	written, _ := vectors.Texts(given["at"])
	at := make([]time.Time, 0, len(written))
	for _, one := range written {
		read, err := moment(one)
		if err != nil {
			return nil, err
		}
		at = append(at, read)
	}
	return at, nil
}

// zoned is a case of a zone answered.
func zoned(kind string, given map[string]any) (any, error) {
	zone, err := schedule.NamedZone(context.Background(), text(given, "zone"))
	if err != nil {
		return nil, err
	}
	defer zone.Close()
	at, err := moments(given)
	if err != nil {
		return nil, err
	}
	switch kind {
	case "fires":
		after, err := moment(text(given, "after"))
		if err != nil {
			return nil, err
		}
		return fired(zone.Fires(context.Background(), text(given, "cron"), after, whole(given, "count")))
	case "quiet":
		return zone.Quiet(context.Background(), text(given, "window"), at)
	case "weekly":
		return zone.Weekly(context.Background(), text(given, "window"), at)
	case "instant":
		instant, there, err := zone.Instant(context.Background(), text(given, "wall"), schedule.Gap(text(given, "gap")))
		if !there {
			return nil, err
		}
		return shown(instant), err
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
		after, err := moment(text(given, "after"))
		if err != nil {
			return nil, err
		}
		return fired(schedule.Interval(context.Background(), whole(given, "minutes"), after, whole(given, "count")))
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
