package problem

import (
	"context"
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

// The kinds of a member a problem does not take, by the first of them that
// holds, in this order.
const (
	// KindName is a name that is empty, longer than 64 bytes, starts with
	// no ASCII letter, or holds what is no ASCII letter, digit or `_`.
	KindName = "name"
	// KindReserved is a name the document writes itself.
	KindReserved = "reserved"
	// KindRepeated is a name the problem has a member of already.
	KindRepeated = "repeated"
	// KindTooMany is a member past the 16 a problem holds.
	KindTooMany = "too_many"
	// KindTooLong is a value longer than 65536 bytes.
	KindTooLong = "too_long"
	// KindTooDeep is a value that nests deeper than 32.
	KindTooDeep = "too_deep"
	// KindJSON is a value that is not one JSON value.
	KindJSON = "json"
)

// The refusals of a member, to errors.Is.
var (
	ErrName     = lunarlight.NewError(KindName, "", nil)
	ErrReserved = lunarlight.NewError(KindReserved, "", nil)
	ErrRepeated = lunarlight.NewError(KindRepeated, "", nil)
	ErrTooMany  = lunarlight.NewError(KindTooMany, "", nil)
	ErrTooLong  = lunarlight.NewError(KindTooLong, "", nil)
	ErrTooDeep  = lunarlight.NewError(KindTooDeep, "", nil)
	ErrJSON     = lunarlight.NewError(KindJSON, "", nil)
)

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
// it is in, its Severity, [Error] where it is empty, the Exit a process
// that ends on it exits with, 1 where it is nil, and what a problem with it
// Means for its reader, whatever happened in particular, empty where its
// Docs alone say it.
type Declared struct {
	Code     string
	Status   uint16
	Title    string
	Docs     string
	Index    string
	Severity Severity
	Exit     *uint8
	Means    string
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
	if d.Means != "" {
		written["means"] = d.Means
	}
	return written
}

// Member is an extension member of a problem's document, as RFC 9457 has
// them: its Name, and its Value as the text of one JSON value, written
// into the document as it is.
type Member struct {
	Name  string
	Value json.RawMessage
}

// State is where a problem stands with respect to being put right, as every
// language spells it.
type State string

// The states.
const (
	// Actionable is of what the reader can put right, where they read of
	// it: what a problem is unless it says otherwise.
	Actionable State = "actionable"
	// Guided is of what the reader has to act on somewhere else.
	Guided State = "guided"
	// Remediable is of what its own raiser can put right, once told to.
	Remediable State = "remediable"
	// Unknown is of what nobody knows how to put right.
	Unknown State = "unknown"
	// Suppressed is of what the reader said that they know of.
	Suppressed State = "suppressed"
)

// Remedy is one thing to do about a problem: the Action, and the Place it is
// done, a command, a page or a setting for the reader to see, empty where it
// names none. Any credential in the place is withheld.
type Remedy struct {
	Action string
	Place  string
}

// written is the remedy as the engine reads one.
func (r Remedy) written() map[string]any {
	written := map[string]any{"action": r.Action}
	if r.Place != "" {
		written["place"] = r.Place
	}
	return written
}

// Came is what a step came to, as every language spells it.
type Came string

// What a step comes to.
const (
	Done    Came = "done"
	Skipped Came = "skipped"
	Failed  Came = "failed"
	// NotReached is of a step that one before it kept from being begun.
	NotReached Came = "not_reached"
)

// Step is one step of the work a problem ended part-way: its Name, what it
// Came to, Because of what a word of the application's own says, empty where
// none does, and whether what it did is Lasting, as going back does not undo
// it.
type Step struct {
	Name    string
	Came    Came
	Because string
	Lasting bool
}

// written is the step as the engine reads one.
func (s Step) written() map[string]any {
	written := map[string]any{"name": s.Name, "came": string(s.Came)}
	if s.Because != "" {
		written["because"] = s.Because
	}
	if s.Lasting {
		written["lasting"] = true
	}
	return written
}

// Problem is a problem: its code as Declared, What happened, what it
// Means, and what there is to do about it, with the Detail for whoever
// runs the service, the wait RetryAfter it is worth trying again, its
// Cause, and the Members its document writes after its own, in their
// order, each left out where it is empty or nil.
//
// State is where it stands, TodoAt where what to do is done, Remedies what
// else there is to do, the most likely first, and Steps what each step of
// the work it ended came to. With MarkingDetail its document says that it
// has a Detail, where it has one.
type Problem struct {
	Declared   Declared
	What       string
	Means      string
	Todo       string
	Detail     string
	RetryAfter *time.Duration
	Cause      *Problem
	Members    []Member

	State         State
	TodoAt        string
	Remedies      []Remedy
	Steps         []Step
	MarkingDetail bool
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
	if p.State != "" {
		written["state"] = p.State
	}
	if p.TodoAt != "" {
		written["todo_at"] = p.TodoAt
	}
	if len(p.Remedies) > 0 {
		remedies := make([]map[string]any, 0, len(p.Remedies))
		for _, remedy := range p.Remedies {
			remedies = append(remedies, remedy.written())
		}
		written["remedies"] = remedies
	}
	if len(p.Steps) > 0 {
		steps := make([]map[string]any, 0, len(p.Steps))
		for _, step := range p.Steps {
			steps = append(steps, step.written())
		}
		written["steps"] = steps
	}
	if p.MarkingDetail {
		written["marking_detail"] = true
	}
	if len(p.Members) > 0 {
		// The value goes as a text, and not as the JSON it is: read as a
		// value on the way, it would be written again in another shape.
		members := make([][2]string, 0, len(p.Members))
		for _, member := range p.Members {
			members = append(members, [2]string{member.Name, string(member.Value)})
		}
		written["members"] = members
	}
	return written
}

// Documented is a problem as its document and the exit code a process
// that ends on it exits with.
type Documented struct {
	// Document is RFC 9457's, with the members the crate writes: `type`,
	// `title`, `status`, `detail` (what happened), `code`, `means`, the one
	// that says what to do, `severity`, `state`, `retry_after`, `remedies`,
	// `steps`, `detail_withheld` and `cause` where it has them, and then the problem's Members. A problem's Detail is no
	// member of it: it is for whoever runs the service. It is the crate's
	// own text, its escapes and the order of its members as every language
	// writes them.
	Document json.RawMessage `json:"document"`
	// Exit is what a process that ends on it exits with.
	Exit int `json:"exit"`
}

// Document is p as its document. It refuses, with an error of kind
// [lunarlight.Request], a problem whose code does not explain itself or
// names no index, and one past the codes the engine keeps, and a member
// the document does not take with [ErrName], [ErrReserved], [ErrRepeated],
// [ErrTooMany], [ErrTooLong], [ErrTooDeep] or [ErrJSON].
func Document(ctx context.Context, p Problem) (Documented, error) {
	return native.Run(ctx, component, func(f *native.Frame) (Documented, error) {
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
func Folded(ctx context.Context, problems []Problem) ([]Said, error) {
	written := make([]map[string]any, 0, len(problems))
	for _, one := range problems {
		written = append(written, one.written())
	}
	return native.Run(ctx, component, func(f *native.Frame) ([]Said, error) {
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
func Explained(ctx context.Context, declared Declared) (bool, error) {
	return native.Run(ctx, component, func(f *native.Frame) (bool, error) {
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
func (r Retry) After(ctx context.Context, attempt uint32, draw *uint64) (Wait, error) {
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
	return native.Run(ctx, component, func(f *native.Frame) (Wait, error) {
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
