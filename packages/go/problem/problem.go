package problem

import (
	"encoding/json"
	"math"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// component is the name the engine carries this package's engine by.
const component = "problem"

// KindOutOfRange is the kind of a draw past 16 bits.
const KindOutOfRange = "out_of_range"

// ErrOutOfRange is a draw past 16 bits, to errors.Is.
var ErrOutOfRange = lunarlight.NewError(KindOutOfRange, "", nil)

// Severity is how bad a problem is, as every language spells it.
type Severity string

// The severities.
const (
	Advisory Severity = "advisory"
	Warning  Severity = "warning"
	Error    Severity = "error"
	Critical Severity = "critical"
)

// Declared is a code as a registry declares it: the Code, the HTTP Status
// it answers with, its Title and the Docs that say what to do, the Index
// it is in, its Severity, [Error] where it is empty, and the Exit a process
// that ends on it exits with, 1 where it is nil.
type Declared struct {
	Code     string
	Status   uint16
	Title    string
	Docs     string
	Index    string
	Severity Severity
	Exit     *uint8
}

// written is the declaration as the engine reads one.
func (d Declared) written() map[string]any {
	written := map[string]any{"code": d.Code, "status": d.Status, "title": d.Title, "docs": d.Docs}
	if d.Index != "" {
		written["index"] = d.Index
	}
	if d.Severity != "" {
		written["severity"] = string(d.Severity)
	}
	if d.Exit != nil {
		written["exit"] = *d.Exit
	}
	return written
}

// Problem is a problem: its code as Declared, What happened, what it
// Means, and what there is to do about it, with the Detail for whoever
// runs the service, the wait RetryAfter it is worth trying again, and its
// Cause, each left out where it is empty or nil.
type Problem struct {
	Declared   Declared
	What       string
	Means      string
	Todo       string
	Detail     string
	RetryAfter *time.Duration
	Cause      *Problem
}

// written is the problem as the engine reads one.
func (p Problem) written() map[string]any {
	written := map[string]any{"declared": p.Declared.written(), "what": p.What, "means": p.Means, "todo": p.Todo}
	if p.Detail != "" {
		written["detail"] = p.Detail
	}
	if p.RetryAfter != nil {
		written["retry_after_ms"] = max(p.RetryAfter.Milliseconds(), 0)
	}
	if p.Cause != nil {
		written["cause"] = p.Cause.written()
	}
	return written
}

// Documented is a problem as its document and the exit code a process
// that ends on it exits with.
type Documented struct {
	// Document is RFC 9457's, with the members the crate writes: `type`,
	// `title`, `status`, `detail` (what happened), `code`, `means`, the one
	// that says what to do, `severity`, and `retry_after` and `cause` where
	// it has them. A problem's Detail is no member of it: it is for whoever
	// runs the service. It is the crate's own text, its escapes and the order of its
	// members as every language writes them.
	Document json.RawMessage `json:"document"`
	// Exit is what a process that ends on it exits with.
	Exit int `json:"exit"`
}

// Document is p as its document. It refuses, with an error of kind
// [lunarlight.Request], a problem whose code does not explain itself or
// names no index, and one past the codes the engine keeps.
func Document(p Problem) (Documented, error) {
	return native.Run(component, func(f *native.Frame) (Documented, error) {
		var documented Documented
		if _, err := f.Call("lunarlight_problem_document", f.JSON(p.written()), f.OutBuffer()); err != nil {
			return documented, err
		}
		return documented, f.TakeJSON(&documented)
	})
}

// Said is a problem said once: its Code and What happened, how many Times
// it came, and how often it came in words, empty where it came once.
type Said struct {
	Code  string
	What  string
	Times int
	Said  string
}

// Folded is problems, each said once, in the order they first came, with
// how often it came. Two are the same where their code and what happened
// are. It refuses what [Document] refuses.
func Folded(problems []Problem) ([]Said, error) {
	written := make([]map[string]any, 0, len(problems))
	for _, one := range problems {
		written = append(written, one.written())
	}
	return native.Run(component, func(f *native.Frame) ([]Said, error) {
		if _, err := f.Call("lunarlight_problem_folded", f.JSON(written), f.OutBuffer()); err != nil {
			return nil, err
		}
		var said []struct {
			Code  string  `json:"code"`
			What  string  `json:"what"`
			Times int     `json:"times"`
			Said  *string `json:"said"`
		}
		if err := f.TakeJSON(&said); err != nil {
			return nil, err
		}
		folded := make([]Said, 0, len(said))
		for _, one := range said {
			made := Said{Code: one.Code, What: one.What, Times: one.Times}
			if one.Said != nil {
				made.Said = *one.Said
			}
			folded = append(folded, made)
		}
		return folded, nil
	})
}

// Explained answers whether what declared declares about a code, without
// the index it is in, explains it, and whether its exit is a failure's. It
// refuses a declaration that names an index with an error of kind
// [lunarlight.Request].
func Explained(declared Declared) (bool, error) {
	return native.Run(component, func(f *native.Frame) (bool, error) {
		if _, err := f.Call("lunarlight_problem_explained", f.JSON(declared.written()), f.OutBool()); err != nil {
			return false, err
		}
		return f.ReadBool()
	})
}

// Backoff is the waits between tries: the First, doubled each time up to
// the Longest, spread over the half below it where Jitter.
type Backoff struct {
	First   time.Duration
	Longest time.Duration
	Jitter  bool
}

// Retry is how often to try, and how long to wait in between: the Backoff
// where it is not the default, 200 ms doubled to 2^53 − 1 ms and not
// spread.
type Retry struct {
	Attempts uint32
	Backoff  *Backoff
}

// Wait is what a retry comes to after an attempt: whether to try Again and
// after how many Millis, and how the failure reads, Said, where it is
// given up on.
type Wait struct {
	Again  bool
	Millis uint64
	Said   string
}

// Duration is the wait, or the longest duration there is where it is
// longer.
func (w Wait) Duration() time.Duration {
	if w.Millis > uint64(math.MaxInt64/int64(time.Millisecond)) {
		return time.Duration(math.MaxInt64)
	}
	return time.Duration(w.Millis) * time.Millisecond
}

// After is what the retry comes to after attempt attempts, with draw, the
// two random bytes read big-endian that spread a jittered wait, where it
// is not nil. It refuses a draw past 16 bits with [ErrOutOfRange].
func (r Retry) After(attempt uint32, draw *uint64) (Wait, error) {
	tries := map[string]any{"attempts": r.Attempts}
	if r.Backoff != nil {
		tries["backoff"] = map[string]any{
			"first_ms":   max(r.Backoff.First.Milliseconds(), 0),
			"longest_ms": max(r.Backoff.Longest.Milliseconds(), 0),
			"jitter":     r.Backoff.Jitter,
		}
	}
	request := map[string]any{"retry": tries, "attempt": attempt, "draw": nil}
	if draw != nil {
		request["draw"] = *draw
	}
	return native.Run(component, func(f *native.Frame) (Wait, error) {
		if _, err := f.Call("lunarlight_problem_retry", f.JSON(request), f.OutBuffer()); err != nil {
			return Wait{}, err
		}
		var said struct {
			WaitMillis *uint64 `json:"wait_ms"`
			Said       *string `json:"said"`
		}
		if err := f.TakeJSON(&said); err != nil {
			return Wait{}, err
		}
		var wait Wait
		if said.WaitMillis != nil {
			wait.Again, wait.Millis = true, *said.WaitMillis
		}
		if said.Said != nil {
			wait.Said = *said.Said
		}
		return wait, nil
	})
}
