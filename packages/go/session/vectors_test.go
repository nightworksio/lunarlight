package session_test

import (
	"context"
	"encoding/hex"
	"errors"
	"fmt"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/session"
)

// Every vector of vectors/session/, answered through this package as the
// bridge's own runner answers it: every cookie's id and form token a
// secret, lent as the library's handle.

// largest is the first whole number past what a double holds apart from
// its neighbour, which a vector writes tagged.
const largest = uint64(1) << 53

// text is what given holds under name, as a text.
func text(given map[string]any, name string) string {
	held, _ := vectors.Text(given[name])
	return held
}

// judged is where the session given describes stands, each of its times the
// instant the vector writes in RFC 3339.
func judged(given map[string]any, limits session.Limits) (session.Standing, error) {
	var times [3]time.Time
	for at, name := range []string{"created", "seen", "now"} {
		read, err := time.Parse(time.RFC3339Nano, text(given, name))
		if err != nil {
			return session.Standing{}, err
		}
		times[at] = read
	}
	return session.StandingOf(context.Background(), times[0], times[1], times[2], limits)
}

// header is a header a vector writes: null, a text or a list of them.
func header(value any) session.Header {
	if one, ok := vectors.Text(value); ok {
		return session.Header{one}
	}
	each, _ := vectors.Texts(value)
	return each
}

// checked is the request a case of site/ writes, checked.
func checked(given map[string]any) (any, error) {
	origins, _ := vectors.Texts(given["origins"])
	request := session.Request{Method: text(given, "method"), Site: header(given["site"]), Origin: header(given["origin"])}
	if form, ok := given["form"].(map[string]any); ok {
		request.Form = &session.Form{Expected: secret.New(text(form, "expected"))}
		if presented, ok := vectors.Text(form["presented"]); ok {
			held := secret.New(presented)
			request.Form.Presented = &held
		}
	}
	sent, err := session.Check(context.Background(), origins, request)
	return map[string]any{"sent": string(sent)}, err
}

// answer is the answer this package gives given, in the shape of its
// expect.
func answer(name string, given map[string]any) (any, error) {
	switch kind := strings.Split(name, "/")[0]; kind {
	case "id":
		random, err := hex.DecodeString(text(given, "drawn"))
		if err != nil {
			return nil, err
		}
		drawn, err := session.Draw(context.Background(), random)
		return map[string]any{"id": drawn.ID.Expose(), "key": drawn.Key}, err
	case "key":
		if presented, ok := vectors.Text(given["presented"]); ok {
			key, err := session.Key(context.Background(), secret.New(presented))
			return map[string]any{"key": key}, err
		}
		key, err := session.ReadKey(context.Background(), text(given, "written"))
		return map[string]any{"key": key}, err
	case "standing":
		idle, _ := vectors.Int(given["idle"])
		absolute, _ := vectors.Int(given["absolute"])
		limits := session.Limits{Idle: uint64(idle), Absolute: uint64(absolute)}
		standing, err := judged(given, limits)
		var left any = standing.Left
		if standing.Left >= largest {
			left = map[string]any{"$integer": strconv.FormatUint(standing.Left, 10)}
		}
		return map[string]any{"standing": string(standing.Stands), "left": left}, err
	case "site":
		return checked(given)
	default:
		return nil, fmt.Errorf("%s is no kind of case of session", kind)
	}
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	vectors.AnswerEvery(t, vectors.Read(t, "session"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "session", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(one.Name, given)
		var refused *session.Error
		if errors.As(err, &refused) {
			return expected, map[string]any{"error": refused.Kind()}, nil
		}
		return expected, map[string]any{"ok": answered}, err
	})
}
