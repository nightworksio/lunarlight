package doctor

import (
	"context"

	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// component is the name the engine carries this package's engine by.
const component = "doctor"

// StepSummary is the most bytes a step's summary takes, which a summary is
// held to unless a caller asks for less: 1 MiB, as a runner takes one.
const StepSummary = 1_048_576

// Status is how a check came out, as every language spells it.
type Status string

// The statuses.
const (
	OK   Status = "ok"
	Warn Status = "warn"
	Fail Status = "fail"
	Skip Status = "skip"
)

// Location is where a finding points: a File, its Line and its Column, a
// line of 0 being the file as a whole and a column of 0 the whole line.
type Location struct {
	File   string
	Line   uint32
	Column uint32
}

// Evidence is one thing a check saw: its Name, and its Value, nil where it
// was never handed over.
type Evidence struct {
	Name  string
	Value *secret.Text
}

// Check is one check, and what it found: its ID and Title, its Status, What
// it found, what it Means and what to do about it, and the Location it
// points at and the Evidence it saw. A [Warn] or a [Fail] says what it
// means and what to do, or, from a check written as sentences, says all
// three in the one sentence of What and leaves the other two empty; any
// check may say either or neither, empty where it says none.
//
// Said is the JSON text of the messages its sentences are said by, each an
// `id` and its `arguments` under `title`, `what`, `means` or `todo`, or
// empty. The JSON rendering writes them, for a reader that has their
// catalog.
type Check struct {
	ID       string
	Title    string
	Status   Status
	What     string
	Means    string
	Todo     string
	Location *Location
	Evidence []Evidence
	Said     string
}

// Report is what a doctor found, made once and rendered as often as it is
// asked.
type Report struct {
	handle *native.Handle
}

// NewReport is the report of the doctor name, of checks, beside
// extension, the JSON text of the application's own object, none where it
// is empty. The JSON and the SARIF renderings write the object as the
// application wrote it, with the space between its tokens taken out. It
// refuses, with an error of kind `request`, an extension that is not one
// JSON object with each key once and a check whose Said holds no message for
// a sentence it has, and quotes nothing of what it was handed.
func NewReport(ctx context.Context, name string, checks []Check, extension string) (*Report, error) {
	var secrets []secret.Secret
	written := make([]map[string]any, 0, len(checks))
	for _, check := range checks {
		one := map[string]any{"id": check.ID, "title": check.Title, "status": string(check.Status), "what": check.What}
		if check.Means != "" {
			one["means"] = check.Means
		}
		if check.Todo != "" {
			one["todo"] = check.Todo
		}
		if check.Said != "" {
			one["said"] = check.Said
		}
		if check.Location != nil {
			one["location"] = map[string]any{"file": check.Location.File, "line": check.Location.Line, "column": check.Location.Column}
		}
		evidence := make([]map[string]any, 0, len(check.Evidence))
		for _, seen := range check.Evidence {
			var value any
			if seen.Value != nil {
				value = lend.Pieces(*seen.Value, &secrets)
			}
			evidence = append(evidence, map[string]any{"name": seen.Name, "value": value})
		}
		one["evidence"] = evidence
		written = append(written, one)
	}
	report := map[string]any{"name": name, "checks": written}
	if extension != "" {
		report["extension"] = extension
	}
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		return f.Made("lunarlight_report_new", "lunarlight_report_free", f.JSON(report), lend.Secrets(f, secrets))
	})
	if err != nil {
		return nil, err
	}
	return &Report{handle: handle}, nil
}

// Close frees the report now, rather than when it is no longer reached.
func (r *Report) Close() { r.handle.Close() }

// Status is its status, the worst of its checks': [OK], [Warn], [Fail], or
// [Skip] where it has no check or every one was skipped.
func (r *Report) Status(ctx context.Context) (Status, error) {
	return native.Run(ctx, component, func(f *native.Frame) (Status, error) {
		said, err := f.StrOf("lunarlight_report_status", f.Handle(r.handle))
		return Status(said), err
	})
}

// ExitCode is the exit code it calls for, where a warning exits with warn
// and a failure with fail: 0 where it holds or was skipped.
func (r *Report) ExitCode(ctx context.Context, warn, fail uint8) (uint8, error) {
	return native.Run(ctx, component, func(f *native.Frame) (uint8, error) {
		return f.U8Of("lunarlight_report_exit_code", f.Handle(r.handle), f.U32(uint32(warn)), f.U32(uint32(fail)))
	})
}

// rendering is what the call name writes of the report, after args.
func (r *Report) rendering(ctx context.Context, name string, args func(f *native.Frame) []native.Arg) (string, error) {
	return native.Run(ctx, component, func(f *native.Frame) (string, error) {
		given := append([]native.Arg{f.Handle(r.handle)}, args(f)...)
		return f.TextOf(name, given...)
	})
}

// none is no argument beyond the report.
func none(*native.Frame) []native.Arg { return nil }

// Text is the report as lines for a person to read.
func (r *Report) Text(ctx context.Context) (string, error) {
	return r.rendering(ctx, "lunarlight_report_text", none)
}

// JSON is the report as JSON, in the format
// schemas/doctor-report.schema.json describes.
func (r *Report) JSON(ctx context.Context) (string, error) {
	return r.rendering(ctx, "lunarlight_report_json", none)
}

// GitHub is the report as annotations on a GitHub Actions run.
func (r *Report) GitHub(ctx context.Context) (string, error) {
	return r.rendering(ctx, "lunarlight_report_github", none)
}

// Markdown is the report as the Markdown of a step's summary, within
// within bytes: [StepSummary] for a summary as a runner takes one.
func (r *Report) Markdown(ctx context.Context, within uint32) (string, error) {
	return r.rendering(ctx, "lunarlight_report_markdown", func(f *native.Frame) []native.Arg {
		return []native.Arg{f.U32(within)}
	})
}

// SARIF is the report as a SARIF 2.1.0 log, with a finding that points at
// no file put at unplaced where it is not empty, and every file written
// from the directory root where it is not empty.
func (r *Report) SARIF(ctx context.Context, unplaced, root string) (string, error) {
	return r.rendering(ctx, "lunarlight_report_sarif", func(f *native.Frame) []native.Arg {
		// An empty text is lent as none, which the engine reads as unset.
		return []native.Arg{f.Text(unplaced), f.Text(root)}
	})
}

// CodeQuality is the report as GitLab's Code Quality, with a finding that
// points at no file put at unplaced where it is not empty.
func (r *Report) CodeQuality(ctx context.Context, unplaced string) (string, error) {
	return r.rendering(ctx, "lunarlight_report_code_quality", func(f *native.Frame) []native.Arg {
		return []native.Arg{f.Text(unplaced)}
	})
}

// Annotations is the report as the annotations of a check run, JSON of
// each check that is one, with its path, line, column, level, title and
// message, and the id of each that is none, with a finding that points at
// no file put at unplaced where it is not empty.
func (r *Report) Annotations(ctx context.Context, unplaced string) (string, error) {
	return r.rendering(ctx, "lunarlight_report_annotations", func(f *native.Frame) []native.Arg {
		return []native.Arg{f.Text(unplaced)}
	})
}
