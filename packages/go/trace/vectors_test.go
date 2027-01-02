package trace_test

import (
	"bytes"
	"context"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/redact"
	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/trace"
)

// Every vector of vectors/trace/, answered through this package as the
// crate's own runner answers it, each text through a redactor of the rules
// that ship.

// collector is the collector every export of a vector is sent to.
const collector = "https://collector.example/v1/"

// clock tells the time it is set to.
type clock struct {
	at time.Time
}

// now is the time it is set to.
func (c *clock) now() time.Time { return c.at }

// drawnEach is how many random bytes a tracer reads for each span: as
// many as a span that begins a trace draws. A span that carries a trace on
// draws its own id from the first of them, and the rest go unread.
const drawnEach = 24

// moment is the instant nanos, its digits, are: every instant of the
// vectors is a whole millisecond.
func moment(nanos any) (time.Time, error) {
	text, _ := nanos.(string)
	var whole int64
	if _, err := fmt.Sscan(text, &whole); err != nil {
		return time.Time{}, fmt.Errorf("%v is no instant: %w", nanos, err)
	}
	return time.UnixMilli(whole / 1_000_000), nil
}

// endpoint is the endpoint of the encoding a case's directory names.
func endpoint(name string) (*trace.Endpoint, error) {
	if strings.Contains(name, "/protobuf/") {
		return trace.ProtobufEndpoint(context.Background(), secret.New(collector))
	}
	return trace.JSONEndpoint(context.Background(), secret.New(collector))
}

// written is what sent carries, as a vector writes it.
func written(name string, sent *trace.Export) (any, error) {
	if sent == nil {
		return nil, nil
	}
	if strings.Contains(name, "/protobuf/") {
		return hex.EncodeToString(sent.Body()), nil
	}
	return vectors.Decode(sent.Body())
}

// attributes is the attributes a vector writes, each an object of its key
// and one of text, int, bool and double, or a list of one of them.
func attributes(given any) ([]trace.Attribute, error) {
	list, _ := given.([]any)
	read := make([]trace.Attribute, 0, len(list))
	for _, item := range list {
		attribute := vectors.Object(item)
		key, _ := attribute["key"].(string)
		said, err := attributeOf(key, attribute)
		if err != nil {
			return nil, err
		}
		read = append(read, said)
	}
	return read, nil
}

// attributeOf is the attribute key of what attribute says.
func attributeOf(key string, attribute map[string]any) (trace.Attribute, error) {
	var none trace.Attribute
	for kind, said := range attribute {
		switch kind {
		case "text":
			text, err := textOf(said)
			return trace.Text(key, text), err
		case "int":
			whole, err := wholeOf(said)
			return trace.Int(key, whole), err
		case "bool":
			flag, err := flagOf(said)
			return trace.Bool(key, flag), err
		case "double":
			double, err := doubleOf(said)
			return trace.Double(key, double), err
		case "texts":
			texts, err := eachOf(said, textOf)
			return trace.Texts(key, texts...), err
		case "ints":
			wholes, err := eachOf(said, wholeOf)
			return trace.Ints(key, wholes...), err
		case "bools":
			flags, err := eachOf(said, flagOf)
			return trace.Bools(key, flags...), err
		case "doubles":
			doubles, err := eachOf(said, doubleOf)
			return trace.Doubles(key, doubles...), err
		}
	}
	return none, fmt.Errorf("%v says no value", attribute)
}

// eachOf is each value of the list given, read by read.
func eachOf[T any](given any, read func(any) (T, error)) ([]T, error) {
	list, ok := given.([]any)
	if !ok {
		return nil, fmt.Errorf("%v is no list", given)
	}
	values := make([]T, 0, len(list))
	for _, item := range list {
		value, err := read(item)
		if err != nil {
			return nil, err
		}
		values = append(values, value)
	}
	return values, nil
}

// textOf is the text given is.
func textOf(given any) (string, error) {
	text, ok := given.(string)
	if !ok {
		return "", fmt.Errorf("%v is no text", given)
	}
	return text, nil
}

// wholeOf is the whole number given is.
func wholeOf(given any) (int64, error) {
	whole, ok := vectors.Int(given)
	if !ok {
		return 0, fmt.Errorf("%v is no whole number", given)
	}
	return whole, nil
}

// flagOf is the flag given is.
func flagOf(given any) (bool, error) {
	flag, ok := given.(bool)
	if !ok {
		return false, fmt.Errorf("%v is no flag", given)
	}
	return flag, nil
}

// doubleOf is the double given is.
func doubleOf(given any) (float64, error) {
	number, ok := given.(json.Number)
	if !ok {
		return 0, fmt.Errorf("%v is no number", given)
	}
	return number.Float64()
}

// receivedIn is the context a vector says a span or a record was received in.
func receivedIn(told map[string]any) (*trace.SpanContext, error) {
	parent, _ := told["traceparent"].(string)
	read, err := trace.ReadTraceparent(context.Background(), parent)
	if err != nil {
		return nil, err
	}
	if state, ok := told["tracestate"].(string); ok {
		if read.State, err = trace.ReadTraceState(context.Background(), state); err != nil {
			return nil, err
		}
	}
	return &read, nil
}

// unhexed is the bytes of the hexadecimal digits value.
func unhexed(value any) ([]byte, error) {
	text, _ := value.(string)
	return hex.DecodeString(text)
}

// drawn is the random bytes a tracer reads to begin the spans a vector
// says with the ids it gives them: drawnEach for each, the trace's id first
// where the span begins a trace.
func drawn(spans []any) ([]byte, error) {
	var read []byte
	for _, one := range spans {
		span := vectors.Object(one)
		var each []byte
		if span["parent"] == nil {
			root, err := unhexed(span["trace_id"])
			if err != nil {
				return nil, err
			}
			each = root
		}
		own, err := unhexed(span["span_id"])
		if err != nil {
			return nil, err
		}
		each = append(each, own...)
		read = append(read, append(each, make([]byte, drawnEach-len(each))...)...)
	}
	return read, nil
}

// parented is the context a span of a vector is begun in: none, one of the
// spans begun before it, by its place, or one received.
func parented(span map[string]any, begun []trace.SpanContext) (*trace.SpanContext, error) {
	above, ok := span["parent"].(map[string]any)
	if !ok {
		return nil, nil
	}
	if place, ok := vectors.Int(above["span"]); ok {
		return &begun[place], nil
	}
	return receivedIn(above)
}

// settled is the status a span of a vector ends with, where it says one.
func settled(span map[string]any) (trace.Status, bool) {
	switch status := span["status"].(type) {
	case string:
		if status == "ok" {
			return trace.StatusOK, true
		}
		return trace.StatusUnset, true
	case map[string]any:
		words, _ := status["error"].(string)
		return trace.ErrorStatus(words), true
	default:
		return trace.Status{}, false
	}
}

// spanned is the context of the span a vector says, begun in parent at its
// start and ended at its end on the clock at.
func spanned(tracer *trace.Tracer, at *clock, span map[string]any, parent *trace.SpanContext) (trace.SpanContext, error) {
	var err error
	if at.at, err = moment(span["start"]); err != nil {
		return trace.SpanContext{}, err
	}
	name, _ := span["name"].(string)
	kind, _ := span["kind"].(string)
	made, err := tracer.Begin(context.Background(), name, trace.Kind(kind), parent)
	if err != nil {
		return trace.SpanContext{}, err
	}
	if made == nil {
		return trace.SpanContext{}, errors.New("a span was not begun")
	}
	told, err := attributes(span["attributes"])
	if err != nil {
		return trace.SpanContext{}, err
	}
	if err := made.Set(context.Background(), told...); err != nil {
		return trace.SpanContext{}, err
	}
	if status, ok := settled(span); ok {
		if err := made.SetStatus(context.Background(), status); err != nil {
			return trace.SpanContext{}, err
		}
	}
	stands, err := made.Context(context.Background())
	if err != nil {
		return trace.SpanContext{}, err
	}
	if at.at, err = moment(span["end"]); err != nil {
		return trace.SpanContext{}, err
	}
	return stands, made.End(context.Background())
}

func traces(name string, given map[string]any) (any, error) {
	spans, _ := given["spans"].([]any)
	random, err := drawn(spans)
	if err != nil {
		return nil, err
	}
	resource, err := attributes(given["resource"])
	if err != nil {
		return nil, err
	}
	sending, err := endpoint(name)
	if err != nil {
		return nil, err
	}
	at := &clock{}
	service, _ := given["service"].(string)
	options := trace.Options{Resource: resource, Clock: at.now, Random: bytes.NewReader(random)}
	if most, ok := vectors.Int(given["bytes"]); ok {
		options.Limits.Bytes = int(most)
	}
	tracer, err := trace.NewTracer(context.Background(), service, sending, redactor(), options)
	if err != nil {
		return nil, err
	}
	var begun []trace.SpanContext
	for _, one := range spans {
		span := vectors.Object(one)
		parent, err := parented(span, begun)
		if err != nil {
			return nil, err
		}
		stands, err := spanned(tracer, at, span, parent)
		if err != nil {
			return nil, err
		}
		begun = append(begun, stands)
	}
	sent, err := tracer.Take(context.Background())
	if err != nil {
		return nil, err
	}
	return written(name, sent)
}

// bounded is the bounds a histogram of a vector lists, or nil where it
// lists none, so the meter's defaults hold.
func bounded(instrument map[string]any) ([]float64, error) {
	listed, ok := instrument["bounds"].([]any)
	if !ok {
		return nil, nil
	}
	bounds := []float64{}
	for _, bound := range listed {
		number, _ := bound.(json.Number)
		value, err := number.Float64()
		if err != nil {
			return nil, err
		}
		bounds = append(bounds, value)
	}
	return bounds, nil
}

// instrumented makes on meter the instrument a vector says, and answers
// its kind.
func instrumented(meter *trace.Meter, instrument map[string]any) (string, error) {
	named, _ := instrument["name"].(string)
	description, _ := instrument["description"].(string)
	unit, _ := instrument["unit"].(string)
	kind, _ := instrument["kind"].(string)
	if kind == "counter" {
		_, err := meter.Counter(context.Background(), named, description, unit)
		return kind, err
	}
	bounds, err := bounded(instrument)
	if err != nil {
		return kind, err
	}
	_, err = meter.Histogram(context.Background(), named, description, unit, bounds)
	return kind, err
}

// held is what meter holds at the end of a step of a vector: the
// Prometheus text where the case's directory names it, else the export it
// takes for sending, as a vector writes it.
func held(name string, meter *trace.Meter, sending *trace.Endpoint) (any, error) {
	if strings.Contains(name, "/prometheus/") {
		text, err := meter.Prometheus(context.Background())
		return text, err
	}
	sent, err := meter.Take(context.Background(), sending)
	if err != nil {
		return nil, err
	}
	return written(name, sent)
}

func metrics(name string, given map[string]any) (any, error) {
	start, err := moment(given["start"])
	if err != nil {
		return nil, err
	}
	at := &clock{at: start}
	options := trace.Options{Clock: at.now}
	if series, ok := vectors.Int(given["series"]); ok {
		options.Limits.Series = int(series)
	}
	service, _ := given["service"].(string)
	temporality, _ := given["temporality"].(string)
	meter, err := trace.NewMeter(context.Background(), service, redactor(), trace.Temporality(temporality), options)
	if err != nil {
		return nil, err
	}
	kinds := map[string]string{}
	instruments, _ := given["instruments"].([]any)
	for _, one := range instruments {
		instrument := vectors.Object(one)
		named, _ := instrument["name"].(string)
		if kinds[named], err = instrumented(meter, instrument); err != nil {
			return nil, err
		}
	}
	sending, err := endpoint(name)
	if err != nil {
		return nil, err
	}
	var taken []any
	steps, _ := given["steps"].([]any)
	for _, one := range steps {
		step := vectors.Object(one)
		recorded, _ := step["record"].([]any)
		for _, record := range recorded {
			if err := measured(meter, kinds, vectors.Object(record)); err != nil {
				return nil, err
			}
		}
		if at.at, err = moment(step["time"]); err != nil {
			return nil, err
		}
		kept, err := held(name, meter, sending)
		if err != nil {
			return nil, err
		}
		taken = append(taken, kept)
	}
	return taken, nil
}

// measured counts or measures what record says of the instrument it names.
func measured(meter *trace.Meter, kinds map[string]string, record map[string]any) error {
	named, _ := record["instrument"].(string)
	told, err := attributes(record["attributes"])
	if err != nil {
		return err
	}
	number, _ := record["value"].(json.Number)
	value, err := number.Float64()
	if err != nil {
		return err
	}
	if kinds[named] == "counter" {
		counter, err := meter.Counter(context.Background(), named, "", "")
		if err != nil {
			return err
		}
		return counter.Add(context.Background(), uint64(value), told...)
	}
	histogram, err := meter.Histogram(context.Background(), named, "", "", nil)
	if err != nil {
		return err
	}
	return histogram.Record(context.Background(), value, told...)
}

func logs(name string, given map[string]any) (any, error) {
	sending, err := endpoint(name)
	if err != nil {
		return nil, err
	}
	at := &clock{}
	service, _ := given["service"].(string)
	logger, err := trace.NewLogger(context.Background(), service, sending, redactor(), trace.Options{Clock: at.now})
	if err != nil {
		return nil, err
	}
	records, _ := given["records"].([]any)
	for _, one := range records {
		record := vectors.Object(one)
		if at.at, err = moment(record["time"]); err != nil {
			return nil, err
		}
		var within *trace.SpanContext
		if told, ok := record["context"].(map[string]any); ok {
			if within, err = receivedIn(told); err != nil {
				return nil, err
			}
		}
		told, err := attributes(record["attributes"])
		if err != nil {
			return nil, err
		}
		severity, _ := record["severity"].(string)
		body, _ := record["body"].(string)
		if err := logger.Emit(context.Background(), trace.Severity(severity), body, within, told...); err != nil {
			return nil, err
		}
	}
	sent, err := logger.Take(context.Background())
	if err != nil {
		return nil, err
	}
	return written(name, sent)
}

// answers is how many of the records of an answers/ case, taken in one
// export, the collector took of those it answered its body of, in JSON.
func answers(given map[string]any) (any, error) {
	records, _ := vectors.Int(given["records"])
	body, _ := given["body"].(string)
	answer := trace.Sent{
		Status:  200,
		Headers: []lunarlight.Header{{Name: "content-type", Value: "application/json"}},
		Body:    []byte(body),
	}
	sending, err := trace.JSONEndpoint(context.Background(), secret.New(collector))
	if err != nil {
		return nil, err
	}
	switch signal, _ := given["signal"].(string); signal {
	case "traces":
		return answeredTraces(records, sending, answer)
	case "metrics":
		return answeredMetrics(records, sending, answer)
	default:
		return answeredLogs(records, sending, answer)
	}
}

// answeredTraces is what answer says of an export of as many spans as records.
func answeredTraces(records int64, sending *trace.Endpoint, answer trace.Sent) (any, error) {
	at := &clock{}
	random := bytes.NewReader(bytes.Repeat([]byte{1}, drawnEach*int(records)))
	tracer, err := trace.NewTracer(context.Background(), "answered", sending, redactor(), trace.Options{Clock: at.now, Random: random})
	if err != nil {
		return nil, err
	}
	for range records {
		made, err := tracer.Begin(context.Background(), "sent", trace.Kind("internal"), nil)
		if err != nil {
			return nil, err
		}
		if made == nil {
			return nil, errors.New("a span was not begun")
		}
		if err := made.End(context.Background()); err != nil {
			return nil, err
		}
	}
	sent, err := tracer.Take(context.Background())
	if err != nil {
		return nil, err
	}
	return tracer.Settle(context.Background(), sent, answer, nil)
}

// answeredMetrics is what answer says of an export of as many series as records.
func answeredMetrics(records int64, sending *trace.Endpoint, answer trace.Sent) (any, error) {
	at := &clock{}
	meter, err := trace.NewMeter(context.Background(), "answered", redactor(), trace.Temporality("cumulative"), trace.Options{Clock: at.now})
	if err != nil {
		return nil, err
	}
	counter, err := meter.Counter(context.Background(), "sent", "", "")
	if err != nil {
		return nil, err
	}
	for record := range records {
		if err := counter.Add(context.Background(), 1, trace.Int("record", record)); err != nil {
			return nil, err
		}
	}
	sent, err := meter.Take(context.Background(), sending)
	if err != nil {
		return nil, err
	}
	return meter.Settle(context.Background(), sent, answer, nil)
}

// answeredLogs is what answer says of an export of as many logs as records.
func answeredLogs(records int64, sending *trace.Endpoint, answer trace.Sent) (any, error) {
	at := &clock{}
	logger, err := trace.NewLogger(context.Background(), "answered", sending, redactor(), trace.Options{Clock: at.now})
	if err != nil {
		return nil, err
	}
	for range records {
		if err := logger.Emit(context.Background(), trace.Severity("info"), "sent", nil); err != nil {
			return nil, err
		}
	}
	sent, err := logger.Take(context.Background())
	if err != nil {
		return nil, err
	}
	return logger.Settle(context.Background(), sent, answer, nil)
}

// redactor is a redactor of the rules that ship.
func redactor() *redact.Redactor {
	made, err := redact.New(context.Background())
	if err != nil {
		panic(err)
	}
	return made
}

// secretOf is the secret value, under the name and bound to the hosts bound says,
// or under none and to nothing where it is nil.
func secretOf(value string, bound any) (secret.Secret, error) {
	given, ok := bound.(map[string]any)
	if !ok {
		return secret.New(value), nil
	}
	name, _ := given["name"].(string)
	listed, _ := vectors.Texts(given["hosts"])
	hosts, err := secret.NewBound(context.Background(), listed...)
	if err != nil {
		return secret.Secret{}, err
	}
	if given["plain"] == true {
		hosts = hosts.OverPlain()
	}
	return secret.NewNamed(name, value).BoundTo(hosts), nil
}

// endpointOf is the host of a collector, or that a secret of it is bound
// elsewhere.
func endpointOf(given map[string]any) (any, error) {
	address, _ := given["url"].(string)
	url, err := secretOf(address, given["url_bound"])
	if err != nil {
		return nil, err
	}
	key, err := secretOf("Bearer tok-4f9a", given["key_bound"])
	if err != nil {
		return nil, err
	}
	header := trace.SecretHeader{Name: "authorization", Value: key}
	var made *trace.Endpoint
	switch encoding, _ := given["encoding"].(string); encoding {
	case "json":
		made, err = trace.JSONEndpoint(context.Background(), url, header)
	case "protobuf":
		made, err = trace.ProtobufEndpoint(context.Background(), url, header)
	case "grpc":
		signal, _ := given["signal"].(string)
		made, err = trace.GRPCEndpoint(context.Background(), url, trace.Signal(signal), header)
	default:
		return nil, fmt.Errorf("no encoding %s", encoding)
	}
	var said *lunarlight.Error
	if errors.As(err, &said) {
		return map[string]any{"error": said.Kind()}, nil
	}
	if err != nil {
		return nil, err
	}
	defer made.Close()
	return map[string]any{"ok": map[string]any{"host": made.Host()}}, nil
}

// refused is the kind err refuses with, where it is a traceparent's or a
// tracestate's.
func refused(err error) (string, bool) {
	var parent *trace.TraceparentError
	if errors.As(err, &parent) {
		return parent.Kind(), true
	}
	var state *trace.TraceStateError
	if errors.As(err, &state) {
		return state.Kind(), true
	}
	return "", false
}

// received is the answer to a context/ case: what its headers hand on.
func received(given map[string]any) (any, error) {
	listed, _ := given["headers"].([]any)
	var headers []lunarlight.Header
	for _, one := range listed {
		pair, _ := vectors.Texts(one)
		if len(pair) != 2 {
			return nil, fmt.Errorf("%v is no header", one)
		}
		headers = append(headers, lunarlight.Header{Name: pair[0], Value: pair[1]})
	}
	read, err := trace.Received(context.Background(), headers)
	if err != nil {
		return nil, err
	}
	if read == nil {
		return map[string]any{"ok": nil}, nil
	}
	return map[string]any{"ok": map[string]any{
		"trace_id": read.TraceID, "parent_id": read.SpanID, "sampled": read.Sampled,
		"tracestate": read.State.Members(),
	}}, nil
}

// answer is what this package answers for the vector of name, in the shape
// of its expect.
func answer(name string, given map[string]any) (any, error) {
	kind, _, _ := strings.Cut(name, "/")
	switch kind {
	case "traceparent":
		text, _ := given["traceparent"].(string)
		read, err := trace.ReadTraceparent(context.Background(), text)
		if why, ok := refused(err); ok {
			return map[string]any{"error": why}, nil
		}
		if err != nil {
			return nil, err
		}
		return map[string]any{"ok": map[string]any{
			"trace_id": read.TraceID, "parent_id": read.SpanID, "sampled": read.Sampled, "written": read.Traceparent(),
		}}, nil
	case "tracestate":
		values, _ := vectors.Texts(given["tracestate"])
		state, err := trace.ReadTraceState(context.Background(), values...)
		if why, ok := refused(err); ok {
			return map[string]any{"error": why}, nil
		}
		if err != nil {
			return nil, err
		}
		return map[string]any{"ok": map[string]any{"members": state.Members(), "written": state.String()}}, nil
	case "context":
		return received(given)
	case "traces":
		read, err := traces(name, given)
		return map[string]any{"ok": read}, err
	case "metrics":
		read, err := metrics(name, given)
		return map[string]any{"ok": read}, err
	case "logs":
		read, err := logs(name, given)
		return map[string]any{"ok": read}, err
	case "answers":
		taken, err := answers(given)
		return map[string]any{"ok": taken}, err
	case "endpoint":
		return endpointOf(given)
	default:
		return nil, fmt.Errorf("%s is no kind of case trace answers", name)
	}
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	ran := vectors.AnswerEvery(t, vectors.Read(t, "trace"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "trace", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(one.Name, given)
		return expected, answered, err
	})
	if ran != 144 {
		t.Fatalf("vectors/trace holds 144 vectors, and %d were read", ran)
	}
}
