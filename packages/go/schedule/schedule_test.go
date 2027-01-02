package schedule_test

import (
	"context"
	"encoding/binary"
	"errors"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/schedule"
)

// utc is the file of a zone that is UTC all year, as RFC 9636 writes a
// file of version 2: each block its header, its one type of offset 0 and
// its abbreviation, and the rule that holds past them.
func utc() []byte {
	block := []byte("TZif2")
	block = append(block, make([]byte, 15)...)
	for _, count := range []uint32{0, 0, 0, 0, 1, 4} {
		block = binary.BigEndian.AppendUint32(block, count)
	}
	block = append(block, 0, 0, 0, 0, 0, 0, 'U', 'T', 'C', 0)
	file := append(append([]byte{}, block...), block...)
	return append(file, []byte("\nUTC0\n")...)
}

func TestAZoneReadFromItsFileIsShownAsOne(t *testing.T) {
	zone, err := schedule.ZoneFromTZif(context.Background(), utc())
	if err != nil {
		t.Fatal(err)
	}
	defer zone.Close()
	if zone.String() != "Zone(tzif)" {
		t.Fatalf("a zone read from its file is shown as %v", zone)
	}
	instant, there, err := zone.Instant(context.Background(), "2026-01-01T00:00:00", schedule.Jump)
	if err != nil || !there || instant != time.Date(2026, 1, 1, 0, 0, 0, 0, time.UTC) {
		t.Fatalf("midnight in UTC is %v: %v", instant, err)
	}
}

func TestAZoneByItsNameIsShownByIt(t *testing.T) {
	zone, err := schedule.NamedZone(context.Background(), "Europe/Amsterdam")
	if err != nil {
		t.Fatal(err)
	}
	defer zone.Close()
	if zone.String() != "Zone(Europe/Amsterdam)" {
		t.Fatalf("a named zone is shown as %v", zone)
	}
	if _, err := zone.Quiet(context.Background(), "22:00-07:00", nil); err != nil {
		t.Fatalf("a window asked of no instant is refused with %v", err)
	}
}

func TestWhatIsNoneIsRefused(t *testing.T) {
	if _, err := schedule.NamedZone(context.Background(), "Nowhere/Atall"); !errors.Is(err, lunarlight.ErrRequest) {
		t.Fatalf("a zone there is not is refused with %v", err)
	}
	if _, err := schedule.ZoneFromTZif(context.Background(), []byte("no file")); !errors.Is(err, lunarlight.ErrRequest) {
		t.Fatalf("what is no file is refused with %v", err)
	}
	_, err := schedule.ReadCron(context.Background(), "61 * * * *")
	var refused *schedule.Error
	if !errors.As(err, &refused) || refused.Error() == "" || refused.Unwrap() == nil {
		t.Fatalf("a minute past the hour is refused with %v", err)
	}
	if field, ok := refused.Field(); !ok || field != "minute" {
		t.Fatalf("a minute past the hour is refused about %q", field)
	}
}

func TestWhatIsAskedPastTheLastInstantIsRefused(t *testing.T) {
	zone, err := schedule.ZoneFromTZif(t.Context(), utc())
	if err != nil {
		t.Fatal(err)
	}
	defer zone.Close()
	past := time.Date(10_000, 1, 1, 0, 0, 0, 0, time.UTC)
	fires, errFires := zone.Fires(t.Context(), "* * * * *", past, 1)
	every, errEvery := schedule.Interval(t.Context(), 1, past, 1)
	quiet, errQuiet := zone.Quiet(t.Context(), "22:00-07:00", []time.Time{past})
	weekly, errWeekly := zone.Weekly(t.Context(), "Mon 22:00-07:00", []time.Time{past})
	if fires != nil || every != nil || quiet != nil || weekly.Written != "" || weekly.Stretches != nil {
		t.Errorf("what is refused is answered %v, %v, %v and %v", fires, every, quiet, weekly)
	}
	for name, err := range map[string]error{"an expression": errFires, "an interval": errEvery, "a window": errQuiet, "a window of days": errWeekly} {
		if !errors.Is(err, lunarlight.ErrRequest) {
			t.Errorf("%s asked past the last instant is answered %v", name, err)
		}
	}
}

// No zone has an instant for a wall clock past the last there is.
func TestAWallClockPastTheLastInstantStandsForNone(t *testing.T) {
	zone, err := schedule.ZoneFromTZif(t.Context(), utc())
	if err != nil {
		t.Fatal(err)
	}
	defer zone.Close()
	if instant, there, err := zone.Instant(t.Context(), "9999-12-31T07:00:00", schedule.Jump); err != nil || there || !instant.IsZero() {
		t.Errorf("a wall clock past the last instant stands for %v, %v: %v", instant, there, err)
	}
	if instant, there, err := zone.Instant(t.Context(), "no time", schedule.Jump); !errors.Is(err, lunarlight.ErrRequest) || there || !instant.IsZero() {
		t.Errorf("a wall clock that is no time stands for %v, %v: %v", instant, there, err)
	}
}
