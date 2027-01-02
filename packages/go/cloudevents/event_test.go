package cloudevents_test

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"log/slog"
	"math"
	"net/http"
	"strings"
	"testing"

	"github.com/nightworksio/lunarlight-go/cloudevents"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
)

// What the vectors do not ask: the crate's constants, what is printed, a
// text that is no UTF-8, and which headers the engine is handed.

// ticket is a credential a producer put where a value goes.
const ticket = "tkt_n0t-a-real-one-7c"

// made is the event id with options, which are to their rules.
func made(t *testing.T, id string, options ...cloudevents.Option) cloudevents.Event {
	t.Helper()
	event, err := cloudevents.New(context.Background(), id, "/s", "t", options...)
	if err != nil {
		t.Fatal(err)
	}
	return event
}

// refusal is the refusal err is.
func refusal(t *testing.T, err error) *cloudevents.Error {
	t.Helper()
	var refused *cloudevents.Error
	if !errors.As(err, &refused) {
		t.Fatalf("it is refused with %v", err)
	}
	return refused
}

func TestTheConstantsAreTheCrates(t *testing.T) {
	tables := vectors.Tables(t, "cloudevents")
	for name, own := range map[string]string{
		"BATCH_JSON": cloudevents.BatchJSON, "EVENT_JSON": cloudevents.EventJSON,
		"HEADER_PREFIX": cloudevents.HeaderPrefix, "SPEC_VERSION": cloudevents.SpecVersion,
	} {
		if tables[name] != own {
			t.Errorf("%s is %q, and the crate's is %v", name, own, tables[name])
		}
	}
	limits := cloudevents.DefaultLimits()
	bounds, _ := tables["LIMITS"].(map[string]any)
	for name, own := range map[string]int{
		"bytes": limits.Bytes, "depth": limits.Depth,
		"extensions": limits.Extensions, "events": limits.Events,
	} {
		if most, ok := vectors.Int(bounds[name]); !ok || most != int64(own) {
			t.Errorf("%s is %d, and the crate's is %v", name, own, bounds[name])
		}
	}
	modes := []string{
		string(cloudevents.BinaryMode), string(cloudevents.StructuredMode), string(cloudevents.BatchedMode),
	}
	if !vectors.Equal(tables["MODES"], anys(modes)) {
		t.Errorf("the modes are %v, and the crate's %v", modes, tables["MODES"])
	}
}

func TestTheKindsAreTheCrates(t *testing.T) {
	kinds := []string{
		cloudevents.KindJSON, cloudevents.KindRepeated, cloudevents.KindTooLarge, cloudevents.KindTooDeep,
		cloudevents.KindTooManyExtensions, cloudevents.KindTooManyEvents, cloudevents.KindNotAnEvent,
		cloudevents.KindNotABatch, cloudevents.KindMode, cloudevents.KindMissing, cloudevents.KindEmpty,
		cloudevents.KindSpecVersion, cloudevents.KindName, cloudevents.KindType, cloudevents.KindCharacters,
		cloudevents.KindEscape, cloudevents.KindURI, cloudevents.KindMediaType, cloudevents.KindTime,
		cloudevents.KindData, cloudevents.KindBothData, cloudevents.KindBase64, cloudevents.KindCharset,
	}
	said, _ := vectors.Tables(t, "cloudevents")["KINDS"].([]any)
	if len(said) != len(kinds) {
		t.Fatalf("there are %d kinds, and the crate has %d", len(kinds), len(said))
	}
	for at, one := range said {
		pair, ok := vectors.Texts(one)
		if !ok || len(pair) != 2 || pair[0] != kinds[at] {
			t.Errorf("kind %d is %q, and the crate's is %v", at, kinds[at], one)
		}
	}
}

// anys is texts as JSON reads a list of them.
func anys(texts []string) []any {
	list := make([]any, 0, len(texts))
	for _, text := range texts {
		list = append(list, text)
	}
	return list
}

func TestAnEventAnswersWhatItIsMadeOf(t *testing.T) {
	event := made(t, "1",
		cloudevents.WithExtension("a", true), cloudevents.WithExtension("b", -5),
		cloudevents.WithExtension("c", "d"), cloudevents.WithJSON([]byte(" [1] ")))
	if event.Extension("a") != true || event.Extension("b") != int32(-5) || event.Extension("c") != "d" {
		t.Errorf("its extensions are %v", event.Extensions())
	}
	if event.Extension("e") != nil {
		t.Error("it has an extension nobody gave it")
	}
	event.Extensions()["a"] = false
	if event.Extension("a") != true {
		t.Error("its extensions are changed from outside")
	}
	if event.Data().Kind() != cloudevents.JSON || string(event.Data().Bytes()) != "[1]" {
		t.Errorf("its data is %s", event.Data().Bytes())
	}
	if none := made(t, "1").Data(); none.Kind() != cloudevents.NoData || len(none.Bytes()) != 0 {
		t.Error("an event with no data has some")
	}
	held := made(t, "1", cloudevents.WithBytes([]byte{0xff, 0})).Data()
	if held.Kind() != cloudevents.Bytes || !bytes.Equal(held.Bytes(), []byte{0xff, 0}) {
		t.Errorf("its bytes are %v", held.Bytes())
	}
}

func TestNothingPrintedShowsAValue(t *testing.T) {
	event := made(t, "1",
		cloudevents.WithSubject(ticket), cloudevents.WithExtension("key", ticket),
		cloudevents.WithJSON([]byte(`"`+ticket+`"`)))
	message, err := cloudevents.Binary(context.Background(), event)
	if err != nil {
		t.Fatal(err)
	}
	received, err := cloudevents.Read(context.Background(), message.Header, message.Body, cloudevents.DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	var logged bytes.Buffer
	slog.New(slog.NewTextHandler(&logged, nil)).Info("sent", "event", event, "message", message)
	shown := []string{logged.String()}
	// fmt calls no method of what is in a field that is not exported.
	job := struct {
		event cloudevents.Event
		data  cloudevents.Data
	}{event, event.Data()}
	for _, one := range []any{event, message, received, event.Data(), job, &job} {
		for _, verb := range []string{"%v", "%+v", "%#v", "%s", "%d", "%x"} {
			shown = append(shown, fmt.Sprintf(verb, one))
		}
	}
	for _, one := range shown {
		if strings.Contains(one, ticket) || strings.Contains(one, fmt.Sprintf("%x", ticket)) {
			t.Errorf("it shows the ticket: %s", one)
		}
	}
	if said := event.String(); said != `Event(id="1", type="t", extensions=[key], Data(json, 23 bytes))` {
		t.Errorf("an event is written as %s", said)
	}
	if said := (cloudevents.Event{}).String(); said != `Event(id="", type="", extensions=[], Data(none))` {
		t.Errorf("the zero event is written as %s", said)
	}
	if said := made(t, "1").Data().GoString(); said != "Data(none)" {
		t.Errorf("no data is written as %s", said)
	}
	if said := message.GoString(); !strings.HasSuffix(said, ", 23 bytes)") {
		t.Errorf("a message is written as %s", said)
	}
}

func TestARefusalNamesItsAttributeAndItsEvent(t *testing.T) {
	_, err := cloudevents.New(context.Background(), "1", "/s", "t", cloudevents.WithSubject(ticket+"\n"))
	refused := refusal(t, err)
	if refused.Kind() != cloudevents.KindCharacters || refused.Attribute != "subject" || refused.Event != -1 {
		t.Errorf("it is refused for %s, %q, %d", refused.Kind(), refused.Attribute, refused.Event)
	}
	if strings.Contains(err.Error(), ticket) || errors.Unwrap(err) == nil {
		t.Errorf("it says %v", err)
	}
	batch := `[{"specversion":"1.0","id":"1","source":"/s","type":"t"},{}]`
	_, err = cloudevents.ReadBatch(context.Background(), []byte(batch), cloudevents.DefaultLimits())
	refused = refusal(t, err)
	if refused.Attribute != "specversion" || refused.Event != 1 {
		t.Errorf("it is refused about %q of event %d", refused.Attribute, refused.Event)
	}
	if refused.Error() != "event 1: specversion: a required attribute is missing" {
		t.Errorf("it says %v", refused)
	}
}

// broken is a text that is no UTF-8.
const broken = "a\xff"

// words is what the crate says of a refusal, by its kind.
func words(t *testing.T) map[string]string {
	t.Helper()
	said := map[string]string{}
	kinds, _ := vectors.Tables(t, "cloudevents")["KINDS"].([]any)
	for _, one := range kinds {
		if pair, ok := vectors.Texts(one); ok && len(pair) == 2 {
			said[pair[0]] = pair[1]
		}
	}
	return said
}

func TestAnAttributeThatIsNoUTF8IsRefusedAndNeverChanged(t *testing.T) {
	said := words(t)[cloudevents.KindCharacters]
	for attribute, option := range map[string]cloudevents.Option{
		"subject": cloudevents.WithSubject(broken), "time": cloudevents.WithTime(broken),
		"dataschema": cloudevents.WithSchema(broken), "datacontenttype": cloudevents.WithContentType(broken),
		"x": cloudevents.WithExtension("x", broken),
	} {
		_, err := cloudevents.New(context.Background(), "1", "/s", "t", option)
		refused := refusal(t, err)
		if refused.Kind() != cloudevents.KindCharacters || refused.Attribute != attribute {
			t.Errorf("%s is refused for %s, %q", attribute, refused.Kind(), refused.Attribute)
		}
		if refused.Error() != attribute+": "+said {
			t.Errorf("%s: it says %v", attribute, refused)
		}
	}
}

func TestARequiredAttributeThatIsNoUTF8IsRefused(t *testing.T) {
	for _, parts := range [][3]string{{broken, "/s", "t"}, {"1", broken, "t"}, {"1", "/s", broken}} {
		_, err := cloudevents.New(context.Background(), parts[0], parts[1], parts[2])
		if refusal(t, err).Kind() != cloudevents.KindCharacters {
			t.Errorf("it is refused with %v", err)
		}
	}
}

func TestDataThatIsNoUTF8IsRefusedAndNeverChanged(t *testing.T) {
	said := words(t)[cloudevents.KindData]
	for _, option := range []cloudevents.Option{
		cloudevents.WithJSON([]byte(`"` + broken + `"`)), cloudevents.WithText(broken),
	} {
		_, err := cloudevents.New(context.Background(), "1", "/s", "t", option)
		refused := refusal(t, err)
		if refused.Kind() != cloudevents.KindData || refused.Attribute != "data" || refused.Event != -1 {
			t.Errorf("data is refused for %s, %q", refused.Kind(), refused.Attribute)
		}
		if refused.Error() != "data: "+said {
			t.Errorf("data: it says %v", refused)
		}
	}
}

// tenant is a type of a caller's own, which is no string of Go's.
type tenant string

func TestAnExtensionOfNoTypeIsRefused(t *testing.T) {
	for _, value := range []any{1.5, 5.0, nil, int64(1) << 31, []int{1}, []byte("x"), tenant("x")} {
		_, err := cloudevents.New(context.Background(), "1", "/s", "t", cloudevents.WithExtension("a", value))
		if refused := refusal(t, err); refused.Kind() != cloudevents.KindType || refused.Attribute != "a" {
			t.Errorf("%v is refused for %s, %q", value, refused.Kind(), refused.Attribute)
		}
	}
}

func TestAnEventReadToAGreaterDepthIsWrittenAgain(t *testing.T) {
	document := `{"specversion":"1.0","id":"1","source":"/s","type":"t","data":` +
		strings.Repeat("[", 200) + strings.Repeat("]", 200) + `}`
	// Limits past what the engine counts are the most it does.
	limits := cloudevents.Limits{Bytes: math.MaxInt, Depth: math.MaxInt, Extensions: math.MaxInt, Events: math.MaxInt}
	event, err := cloudevents.ReadJSON(context.Background(), []byte(document), limits)
	if err != nil {
		t.Fatal(err)
	}
	written, err := cloudevents.WriteJSON(context.Background(), event)
	if err != nil || string(written) != document {
		t.Errorf("it is written as %s, %v", written, err)
	}
}

func TestALimitLeftZeroIsTheDefaultAndOneBelowTakesNone(t *testing.T) {
	event := func(more string) string {
		return `{"specversion":"1.0","id":"1","source":"/s","type":"t"` + more + `}`
	}
	nested := func(depth int) string {
		return event(`,"data":` + strings.Repeat("[", depth) + strings.Repeat("]", depth))
	}
	extended := func(count int) string {
		var more strings.Builder
		for at := range count {
			fmt.Fprintf(&more, `,"x%d":1`, at)
		}
		return event(more.String())
	}
	defaults := cloudevents.DefaultLimits()
	padded := func(size int) string {
		return event("") + strings.Repeat(" ", size-len(event("")))
	}
	none := cloudevents.Limits{Bytes: -1, Depth: -1, Extensions: -1, Events: -1}
	for _, one := range []struct {
		document string
		limits   cloudevents.Limits
		kind     string
	}{
		{padded(defaults.Bytes), cloudevents.Limits{}, ""},
		{padded(defaults.Bytes + 1), cloudevents.Limits{}, cloudevents.KindTooLarge},
		{extended(defaults.Extensions), cloudevents.Limits{}, ""},
		{extended(defaults.Extensions + 1), cloudevents.Limits{}, cloudevents.KindTooManyExtensions},
		{nested(100), cloudevents.Limits{Bytes: 1000}, ""},
		{nested(defaults.Depth + 1), cloudevents.Limits{Bytes: 1000}, cloudevents.KindTooDeep},
		{extended(1), cloudevents.Limits{Extensions: none.Extensions}, cloudevents.KindTooManyExtensions},
		{event(""), cloudevents.Limits{Extensions: none.Extensions}, ""},
		{event(""), cloudevents.Limits{Bytes: none.Bytes}, cloudevents.KindTooLarge},
		{event(""), cloudevents.Limits{Depth: none.Depth}, cloudevents.KindTooDeep},
	} {
		_, err := cloudevents.ReadJSON(context.Background(), []byte(one.document), one.limits)
		kind := ""
		if err != nil {
			kind = refusal(t, err).Kind()
		}
		if kind != one.kind {
			t.Errorf("%d bytes within %v are refused with %q", len(one.document), one.limits, kind)
		}
	}
	batch := func(count int) []byte {
		return []byte("[" + strings.TrimSuffix(strings.Repeat(event("")+",", count), ",") + "]")
	}
	if events, err := cloudevents.ReadBatch(context.Background(), batch(defaults.Events), cloudevents.Limits{}); err != nil || len(events) != defaults.Events {
		t.Errorf("as many events as the default are read as %d, %v", len(events), err)
	}
	_, err := cloudevents.ReadBatch(context.Background(), batch(defaults.Events+1), cloudevents.Limits{})
	if refusal(t, err).Kind() != cloudevents.KindTooManyEvents {
		t.Errorf("one event more than the default is refused with %v", err)
	}
	_, err = cloudevents.ReadBatch(context.Background(), batch(1), cloudevents.Limits{Events: none.Events})
	if refusal(t, err).Kind() != cloudevents.KindTooManyEvents {
		t.Errorf("an event past none is refused with %v", err)
	}
}

func TestABatchIsWrittenAndReadInItsOrder(t *testing.T) {
	batch, err := cloudevents.WriteBatch(context.Background(), []cloudevents.Event{made(t, "1"), made(t, "2")})
	if err != nil {
		t.Fatal(err)
	}
	events, err := cloudevents.ReadBatch(context.Background(), batch, cloudevents.DefaultLimits())
	if err != nil || len(events) != 2 || events[0].ID() != "1" || events[1].ID() != "2" {
		t.Errorf("the batch is read as %v, %v", events, err)
	}
}

func TestAHeaderThatIsNoEventsIsPassedOver(t *testing.T) {
	message, err := cloudevents.Binary(context.Background(), made(t, "1", cloudevents.WithExtension("tenant", "acme")))
	if err != nil {
		t.Fatal(err)
	}
	header := message.Header.Clone()
	header.Set("Authorization", "Bearer "+ticket)
	header.Set("Cex", "x")
	received, err := cloudevents.Read(context.Background(), header, message.Body, cloudevents.DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	if received.Mode != cloudevents.BinaryMode || len(received.Events) != 1 || len(received.Events[0].Extensions()) != 1 {
		t.Errorf("it is read as %v", received)
	}
	if received.Events[0].Extension("tenant") != "acme" {
		t.Error("an extension is lost on the way")
	}
	// The limit counts the headers of the event alone.
	limits := cloudevents.DefaultLimits()
	limits.Bytes = len("specversion1.0id1source/stypettenantacme")
	if _, err := cloudevents.Read(context.Background(), header, message.Body, limits); err != nil {
		t.Errorf("the headers of the event are counted with others: %v", err)
	}
	_, err = cloudevents.Read(context.Background(), http.Header{}, nil, limits)
	if refusal(t, err).Kind() != cloudevents.KindMissing {
		t.Errorf("a message that is no event is refused with %v", err)
	}
}
