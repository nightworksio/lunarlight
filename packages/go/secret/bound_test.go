package secret_test

import (
	"encoding/json"
	"errors"
	"fmt"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/secret"
)

// loginURL is a URL with a login, which is no host, and whose password no
// refusal may quote.
const loginURL = "https://user:hunter2@api.example"

// The hosts the tests bind a secret to and send it to, and an address.
const (
	// apiHost is the host a key is bound to.
	apiHost = "api.example"
	// cdnHost is another host of the same service.
	cdnHost = "cdn.example"
	// evilHost is a host no secret is bound to.
	evilHost = "evil.example"
	// hostA is the first of two hosts a binding is narrowed over.
	hostA = "a.example"
	// hostB is the second of them.
	hostB = "b.example"
	// anAddress is an address of the range kept for documentation.
	anAddress = "192.0.2.1"
)

// boundTo is the hosts hosts, which are read.
func boundTo(t *testing.T, hosts ...string) secret.Bound {
	t.Helper()
	read, err := secret.NewBound(t.Context(), hosts...)
	if err != nil {
		t.Fatalf("the hosts %v are refused: %v", hosts, err)
	}
	return read
}

// apiKey is a named secret bound to one host.
func apiKey(t *testing.T) secret.Secret {
	t.Helper()
	return secret.NewNamed("API_KEY", value).BoundTo(boundTo(t, apiHost))
}

// refusal is the refusal err is, which it must be.
func refusal(t *testing.T, err error) *secret.Misdirected {
	t.Helper()
	var refused *secret.Misdirected
	if !errors.As(err, &refused) {
		t.Fatalf("a request that is misdirected answers %v", err)
	}
	return refused
}

func TestAListOfHostsIsReadEachOnceNamesBeforeAddresses(t *testing.T) {
	read := boundTo(t, "cdn.example.", "203.0.113.10", "API.example", apiHost, "[2001:db8:0::7]", anAddress)
	want := []string{apiHost, cdnHost, anAddress, "203.0.113.10", "[2001:db8::7]"}
	if !slices.Equal(read.Hosts(), want) {
		t.Fatalf("the hosts are read as %v", read.Hosts())
	}
	if read.TakesPlain() {
		t.Fatal("a binding takes plain http without being told to")
	}
	if none := boundTo(t); none.Hosts() == nil || len(none.Hosts()) != 0 {
		t.Fatalf("no hosts are read as %v", none.Hosts())
	}
	if label := boundTo(t, "XN--BCHER-KVA.example"); !slices.Equal(label.Hosts(), []string{"xn--bcher-kva.example"}) {
		t.Fatalf("an A-label is read as %v", label.Hosts())
	}
	read.Hosts()[0] = evilHost
	if read.Hosts()[0] != apiHost {
		t.Fatal("the hosts a binding answers are its own, and can be written over")
	}
}

// refusedEntry fails where hosts are not refused for the entry at place,
// for reason at the byte at, by a list and by a secret alike.
func refusedEntry(t *testing.T, hosts []string, place int, reason secret.HostFault, at int) {
	t.Helper()
	_, err := secret.NewBound(t.Context(), hosts...)
	var refused *secret.BoundError
	if !errors.As(err, &refused) {
		t.Fatalf("a list with a %s answers %v", reason, err)
	}
	if refused.Kind() != "not_a_host" || refused.Kind() != secret.NotAHost {
		t.Fatalf("a refused entry is of kind %s", refused.Kind())
	}
	if refused.Place != place || refused.Reason != reason || refused.At != at {
		t.Fatalf("a %s at place %d is refused as %s at place %d, byte %d", reason, place, refused.Reason, refused.Place, refused.At)
	}
	opening := fmt.Sprintf("host number %d a secret is bound to is not a name or an address on its own: ", place)
	closing := fmt.Sprintf(", at byte %d", at)
	if said := refused.Error(); !strings.HasPrefix(said, opening) || !strings.HasSuffix(said, closing) {
		t.Fatalf("a %s is refused in the words %q", reason, said)
	}
	held, err := secret.NewNamed("API_KEY", value).OnlyTo(t.Context(), hosts...)
	var again *secret.BoundError
	if !errors.As(err, &again) || again.Place != place || again.Reason != reason || again.At != at ||
		again.Error() != refused.Error() {
		t.Fatalf("a secret bound to a %s answers %v", reason, err)
	}
	if held.Expose() != "" {
		t.Fatal("a secret that could not be bound is handed back")
	}
}

func TestAnEntryThatIsNoHostIsRefusedByItsPlace(t *testing.T) {
	cases := []struct {
		hosts  []string
		place  int
		reason secret.HostFault
		at     int
	}{
		{[]string{""}, 1, secret.HostEmpty, 0},
		{[]string{strings.Repeat(strings.Repeat("a", 63)+".", 3) + strings.Repeat("a", 63)}, 1, secret.HostTooLong, 253},
		{[]string{"a..b"}, 1, secret.HostEmptyLabel, 2},
		{[]string{"api." + strings.Repeat("a", 64)}, 1, secret.HostLabelTooLong, 67},
		{[]string{apiHost, loginURL}, 2, secret.HostCharacter, 5},
		{[]string{"*.api.example"}, 1, secret.HostCharacter, 0},
		{[]string{apiHost, cdnHost, "-api.example"}, 3, secret.HostHyphen, 0},
		{[]string{"127.1"}, 1, secret.HostAddress, 0},
		{[]string{"[2001:db8::7"}, 1, secret.HostAddress, 0},
		{[]string{"xn--a.example"}, 1, secret.HostUnreached, 0},
	}
	for _, one := range cases {
		refusedEntry(t, one.hosts, one.place, one.reason, one.at)
	}
}

func TestARefusedEntryIsNeverQuoted(t *testing.T) {
	_, err := secret.NewBound(t.Context(), loginURL)
	var refused *secret.BoundError
	if !errors.As(err, &refused) {
		t.Fatalf("a URL with a login is taken for a host: %v", err)
	}
	for _, shown := range append(printed(t, refused), printed(t, *refused)...) {
		if strings.Contains(shown, "hunter2") || strings.Contains(shown, apiHost) {
			t.Fatalf("a refused entry is quoted: %s", shown)
		}
	}
}

func TestABoundSecretGoesToItsHostsOverHTTPSAlone(t *testing.T) {
	held := apiKey(t)
	for _, host := range []string{apiHost, "API.Example.", "api.example."} {
		if err := held.Misdirected(t.Context(), host, true); err != nil {
			t.Fatalf("a secret is not sent to %s, which it is bound to: %v", host, err)
		}
	}
	unlisted := refusal(t, held.Misdirected(t.Context(), "Evil.Example", true))
	if unlisted.Reason() != secret.Unlisted || unlisted.Kind() != "unlisted" {
		t.Fatalf("another host is refused as %s", unlisted.Kind())
	}
	if name, named := unlisted.Secret(); name != "API_KEY" || !named {
		t.Fatalf("the refusal names the secret %q", name)
	}
	if host, hosted := unlisted.Host(); host != evilHost || !hosted {
		t.Fatalf("the refusal names the host %q", host)
	}
	if said := unlisted.Error(); said != "a secret bound to hosts goes to no other, and evil.example is not one of them, in the secret API_KEY" {
		t.Fatalf("another host is refused in the words %q", said)
	}
}

func TestABoundSecretGoesToNoHostThatIsNearItsOwnNorOverPlainHTTP(t *testing.T) {
	held := apiKey(t)
	for _, near := range []string{"www.api.example", "example", "api.example.evil.example", "evilapi.example"} {
		if refused := refusal(t, held.Misdirected(t.Context(), near, true)); refused.Reason() != secret.Unlisted {
			t.Fatalf("%s is refused as %s", near, refused.Kind())
		}
	}
	plain := refusal(t, held.Misdirected(t.Context(), apiHost, false))
	if plain.Reason() != secret.PlainHTTP || plain.Kind() != "plain" {
		t.Fatalf("plain http is refused as %s", plain.Kind())
	}
	if host, hosted := plain.Host(); host != apiHost || !hosted {
		t.Fatalf("the refusal of plain http names the host %q", host)
	}
	if said := plain.Error(); said != "a secret bound to hosts goes over https alone, and the request to api.example is plain http, in the secret API_KEY" {
		t.Fatalf("plain http is refused in the words %q", said)
	}
	if refused := refusal(t, held.Misdirected(t.Context(), evilHost, false)); refused.Reason() != secret.Unlisted {
		t.Fatalf("plain http to another host is refused as %s, and the host is read first", refused.Kind())
	}
}

func TestABoundSecretGoesToNoURLWithoutAHost(t *testing.T) {
	held := apiKey(t)
	for _, host := range []string{"", "api.example:443", "https://api.example", "a..b", "xn--a.example", "api\xff.example"} {
		hostless := refusal(t, held.Misdirected(t.Context(), host, true))
		if hostless.Reason() != secret.Hostless || hostless.Kind() != "hostless" {
			t.Fatalf("%q is refused as %s", host, hostless.Kind())
		}
		if read, hosted := hostless.Host(); read != "" || hosted {
			t.Fatalf("what stands in the place of a host is shown: %q", read)
		}
		if said := hostless.Error(); said != "a secret bound to hosts goes to no URL without a host that is a name or an address every reader finds, in the secret API_KEY" {
			t.Fatalf("no host is refused in the words %q", said)
		}
	}
}

func TestARefusalOfASecretWithNoNameNamesNone(t *testing.T) {
	held := secret.New(value).BoundTo(boundTo(t, apiHost))
	words := []struct {
		host   string
		secure bool
		said   string
	}{
		{"", true, "a secret bound to hosts goes to no URL without a host that is a name or an address every reader finds"},
		{evilHost, true, "a secret bound to hosts goes to no other, and evil.example is not one of them"},
		{apiHost, false, "a secret bound to hosts goes over https alone, and the request to api.example is plain http"},
	}
	for _, one := range words {
		refused := refusal(t, held.Misdirected(t.Context(), one.host, one.secure))
		if name, named := refused.Secret(); name != "" || named {
			t.Fatalf("a secret with no name is named %q", name)
		}
		if refused.Error() != one.said {
			t.Fatalf("a secret with no name is refused in the words %q", refused.Error())
		}
	}
}

func TestABindingThatTakesPlainHTTPSaysSo(t *testing.T) {
	plain := boundTo(t, "localhost").OverPlain()
	if !plain.TakesPlain() || !slices.Equal(plain.Hosts(), []string{"localhost"}) {
		t.Fatalf("a binding over plain http is %v", plain)
	}
	held := secret.New(value).BoundTo(plain)
	if err := held.Misdirected(t.Context(), "localhost", false); err != nil {
		t.Fatalf("a binding that takes plain http refuses it: %v", err)
	}
	if err := held.Misdirected(t.Context(), "localhost", true); err != nil {
		t.Fatalf("a binding that takes plain http refuses https: %v", err)
	}
	if refused := refusal(t, held.Misdirected(t.Context(), evilHost, false)); refused.Reason() != secret.Unlisted {
		t.Fatalf("another host over plain http is refused as %s", refused.Kind())
	}
	if !plain.Admits(t.Context(), "LOCALHOST", false) || plain.Admits(t.Context(), evilHost, true) || plain.Admits(t.Context(), "", true) {
		t.Fatal("a binding over plain http admits what it should not, or not what it should")
	}
	strict := boundTo(t, "localhost")
	if strict.Admits(t.Context(), "localhost", false) || !strict.Admits(t.Context(), "localhost", true) {
		t.Fatal("a binding admits plain http, or refuses https")
	}
}

func TestASecretBoundToNoHostsGoesAnywhereAndOneBoundToNoneNowhere(t *testing.T) {
	free := secret.NewNamed("API_KEY", value)
	if _, isBound := free.Bound(); isBound {
		t.Fatal("a secret is bound without being told to")
	}
	if _, carried := free.Carried(); carried {
		t.Fatal("a secret bound to nothing is carried")
	}
	if free.Misdirected(t.Context(), evilHost, false) != nil || free.Misdirected(t.Context(), "", false) != nil {
		t.Fatal("a secret bound to nothing is refused")
	}
	nowhere, err := free.OnlyTo(t.Context())
	if err != nil {
		t.Fatalf("a secret is not bound to no hosts: %v", err)
	}
	listed, isBound := nowhere.Bound()
	if !isBound || !listed.Equal(secret.Bound{}) || len(listed.Hosts()) != 0 {
		t.Fatalf("a secret bound to no hosts is %v", listed)
	}
	if refused := refusal(t, nowhere.Misdirected(t.Context(), apiHost, true)); refused.Reason() != secret.Unlisted {
		t.Fatalf("a secret bound to no hosts is refused as %s", refused.Kind())
	}
	if (secret.Bound{}).Admits(t.Context(), apiHost, true) {
		t.Fatal("the zero binding admits a host")
	}
}

func TestASecretBoundTwiceIsNarrowedAndNeverWidened(t *testing.T) {
	first := boundTo(t, "c.example", hostA, hostB)
	second := boundTo(t, hostB, hostA, anAddress)
	if both := first.Narrowed(second); !slices.Equal(both.Hosts(), []string{hostA, hostB}) {
		t.Fatalf("two bindings are narrowed to %v", both.Hosts())
	}
	if !second.Narrowed(first).Equal(first.Narrowed(second)) {
		t.Fatal("two bindings are narrowed otherwise the other way round")
	}
	for _, one := range [][3]bool{{false, false, false}, {true, false, false}, {false, true, false}, {true, true, true}} {
		left, right := first, second
		if one[0] {
			left = left.OverPlain()
		}
		if one[1] {
			right = right.OverPlain()
		}
		if left.Narrowed(right).TakesPlain() != one[2] {
			t.Fatalf("bindings that take plain http as %v are narrowed to one that takes it otherwise", one)
		}
	}
	held, err := secret.NewNamed("API_KEY", value).BoundTo(first).OnlyTo(t.Context(), hostB, "d.example")
	if err != nil {
		t.Fatalf("a bound secret is not bound again: %v", err)
	}
	if narrowed, _ := held.Bound(); !narrowed.Equal(boundTo(t, hostB)) {
		t.Fatalf("a secret bound twice is bound to %v", narrowed)
	}
	if held.Misdirected(t.Context(), hostB, true) != nil || held.Misdirected(t.Context(), "d.example", true) == nil || held.Misdirected(t.Context(), hostA, true) == nil {
		t.Fatal("a secret bound twice goes where one binding alone lets it")
	}
	if nothing := boundTo(t, hostA).Narrowed(boundTo(t, hostB)); nothing.Hosts() == nil || len(nothing.Hosts()) != 0 {
		t.Fatalf("bindings that share no host are narrowed to %v", nothing.Hosts())
	}
}

func TestTwoBindingsAreEqualWhereTheirHostsAndTheirPlainAre(t *testing.T) {
	one := boundTo(t, hostA, hostB)
	if !one.Equal(boundTo(t, "B.example", "a.example.")) {
		t.Fatal("the same hosts written otherwise are another binding")
	}
	if one.Equal(boundTo(t, hostA)) || one.Equal(one.OverPlain()) || one.OverPlain().Equal(one) {
		t.Fatal("other hosts, or plain http, are the same binding")
	}
	if !one.OverPlain().Equal(one.OverPlain()) {
		t.Fatal("a binding over plain http is not itself")
	}
}

func TestABindingIsShownAsItsHosts(t *testing.T) {
	shown := []struct {
		one  secret.Bound
		want string
	}{
		{secret.Bound{}, "bound to no host"},
		{boundTo(t, hostB, hostA), "bound to a.example, b.example"},
		{boundTo(t, hostA).OverPlain(), "bound to a.example, over plain http too"},
		{secret.Bound{}.OverPlain(), "bound to no host, over plain http too"},
		{boundTo(t, "[2001:db8::7]", hostA), "bound to a.example, [2001:db8::7]"},
		{boundTo(t, hostA, hostB).OverPlain(), "bound to a.example, b.example, over plain http too"},
	}
	for _, each := range shown {
		if each.one.String() != each.want || fmt.Sprint(each.one) != each.want {
			t.Fatalf("a binding is shown as %q, and not as %q", each.one.String(), each.want)
		}
	}
}

func TestWhatIsMadeFromABoundSecretKeepsItsNameAndItsHosts(t *testing.T) {
	at := time.Date(2026, 1, 2, 3, 4, 5, 0, time.UTC)
	held := apiKey(t).WithExpires(at)
	if kept, isBound := held.Bound(); !isBound || !kept.Equal(boundTo(t, apiHost)) {
		t.Fatal("a secret that is given an expiry loses its hosts")
	}
	if expires, timed := held.BoundTo(boundTo(t, apiHost)).Expires(); !timed || !expires.Equal(at) {
		t.Fatal("a secret that is bound loses its expiry")
	}
	made := held.Derived("made-of-" + value)
	if made.Expose() != "made-of-"+value {
		t.Fatal("what is made from a secret holds another value than it was given")
	}
	if name, named := made.Name(); name != "API_KEY" || !named {
		t.Fatalf("what is made from a secret is named %q", name)
	}
	if kept, isBound := made.Bound(); !isBound || !kept.Equal(boundTo(t, apiHost)) {
		t.Fatal("what is made from a bound secret loses its hosts")
	}
	if _, timed := made.Expires(); timed {
		t.Fatal("what is made from a secret keeps its expiry")
	}
	if refused := refusal(t, made.Misdirected(t.Context(), evilHost, true)); refused.Reason() != secret.Unlisted {
		t.Fatalf("what is made from a bound secret is refused as %s", refused.Kind())
	}
	free := secret.New(value).Derived("other")
	if _, named := free.Name(); named {
		t.Fatal("what is made from a secret with no name has one")
	}
	if _, isBound := free.Bound(); isBound {
		t.Fatal("what is made from a secret bound to nothing is bound")
	}
}

func TestTwoSecretsAreTheSameWhereTheirHostsAre(t *testing.T) {
	one := apiKey(t)
	if !one.SameAs(apiKey(t)) {
		t.Fatal("two secrets bound alike are not the same")
	}
	free := secret.NewNamed("API_KEY", value)
	if one.SameAs(free) || free.SameAs(one) {
		t.Fatal("a bound secret is the same as one that is not")
	}
	if one.SameAs(free.BoundTo(boundTo(t, cdnHost))) || one.SameAs(free.BoundTo(boundTo(t, apiHost).OverPlain())) {
		t.Fatal("secrets bound otherwise are the same")
	}
	if nowhere := free.BoundTo(secret.Bound{}); nowhere.SameAs(free) || free.SameAs(nowhere) {
		t.Fatal("a secret bound to no hosts is the same as one bound to nothing")
	}
}

func TestARequestKeepsTheNameAndTheHostsOfABoundSecret(t *testing.T) {
	carried, isBound := apiKey(t).Carried()
	if !isBound {
		t.Fatal("a bound secret is not carried")
	}
	if name, named := carried.Name(); name != "API_KEY" || !named {
		t.Fatalf("what is carried is named %q", name)
	}
	if !carried.Bound().Equal(boundTo(t, apiHost)) {
		t.Fatalf("what is carried is %v", carried.Bound())
	}
	if err := carried.Misdirected(t.Context(), apiHost, true); err != nil {
		t.Fatalf("what is carried is not sent to its host: %v", err)
	}
	refused := refusal(t, carried.Misdirected(t.Context(), apiHost, false))
	if name, named := refused.Secret(); refused.Reason() != secret.PlainHTTP || name != "API_KEY" || !named {
		t.Fatalf("what is carried is refused as %s, in the secret %q", refused.Kind(), name)
	}
	unnamed, _ := secret.New(value).BoundTo(boundTo(t, apiHost)).Carried()
	if name, named := unnamed.Name(); name != "" || named {
		t.Fatalf("what is carried of a secret with no name is named %q", name)
	}
	if _, named := refusal(t, unnamed.Misdirected(t.Context(), evilHost, true)).Secret(); named {
		t.Fatal("a refusal of what is carried with no name names one")
	}
}

func TestATextIsHeldToWhatEveryBoundSecretInItLetsThrough(t *testing.T) {
	first := secret.NewNamed("FIRST", value).BoundTo(boundTo(t, hostA, hostB).OverPlain())
	second := secret.NewNamed("SECOND", value).BoundTo(boundTo(t, hostB, "c.example"))
	free := secret.New(value)
	plain := secret.TextOf(secret.Plain("https://a.example/?key=")).AndSecret(free)
	if _, isBound := plain.Bound(); isBound || len(plain.Carried()) != 0 {
		t.Fatal("a text none of whose secrets is bound is bound")
	}
	text := plain.AndSecret(first).And("&").AndSecret(second)
	carried := text.Carried()
	if len(carried) != 2 {
		t.Fatalf("a text with two bound secrets carries %d", len(carried))
	}
	if name, _ := carried[0].Name(); name != "FIRST" {
		t.Fatalf("the first bound secret of a text is %q", name)
	}
	if name, _ := carried[1].Name(); name != "SECOND" {
		t.Fatalf("the second bound secret of a text is %q", name)
	}
	whole, isBound := text.Bound()
	if !isBound || !whole.Equal(boundTo(t, hostB)) {
		t.Fatalf("a text of two bound secrets is %v", whole)
	}
	alone, _ := plain.AndSecret(first).Bound()
	if !alone.Equal(boundTo(t, hostA, hostB).OverPlain()) {
		t.Fatalf("a text of one bound secret is %v", alone)
	}
}

func TestNothingPrintsABoundSecret(t *testing.T) {
	held := apiKey(t)
	listed, _ := held.Bound()
	carried, _ := held.Carried()
	unlisted := refusal(t, held.Misdirected(t.Context(), evilHost, true))
	hostless := refusal(t, held.Misdirected(t.Context(), "", true))
	plain := refusal(t, held.Misdirected(t.Context(), apiHost, false))
	text := secret.TextOf(secret.Plain("Bearer ")).AndSecret(held)
	every := map[string]any{
		"a bound secret":            held,
		"a pointer to one":          &held,
		"its hosts":                 listed,
		"what a request keeps":      carried,
		"a text of one":             text,
		"what a text carries":       text.Carried(),
		"a held bound secret":       secret.Hold(held),
		"what is made from one":     held.Derived(value),
		"a refusal for the host":    unlisted,
		"a refusal for no host":     hostless,
		"a refusal for plain http":  plain,
		"a refusal that is copied":  *unlisted,
		"a refusal as an error":     error(unlisted),
		"a refusal that is wrapped": fmt.Errorf("not sent: %w", unlisted),
	}
	for name, shown := range every {
		shownOnly(t, name, shown)
	}
	redaction := "[REDACTED:API_KEY]"
	rendered := []string{held.String(), held.GoString(), held.Redacted()}
	for _, verb := range []string{"%v", "%+v", "%#v", "%s"} {
		rendered = append(rendered, fmt.Sprintf(verb, held), fmt.Sprintf(verb, &held))
	}
	for _, one := range rendered {
		if one != redaction {
			t.Fatalf("a bound secret is shown as %q", one)
		}
	}
	written, err := json.Marshal(held)
	if err != nil || string(written) != `"`+redaction+`"` {
		t.Fatalf("a bound secret is written as %s: %v", written, err)
	}
	if text, err := held.MarshalText(); err != nil || string(text) != redaction {
		t.Fatalf("a bound secret is written as the text %s: %v", text, err)
	}
	if _, err := held.MarshalBinary(); err == nil {
		t.Fatal("a bound secret is encoded")
	}
	for _, verb := range []string{"%v", "%+v", "%#v"} {
		if said := fmt.Sprintf(verb, struct{ Key secret.Secret }{held}); !strings.Contains(said, redaction) {
			t.Fatalf("a struct that holds a bound secret is shown as %q", said)
		}
	}
}
