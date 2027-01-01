package secret

import (
	"context"
	"encoding/json"
	"errors"
	"slices"
	"strings"
	"unicode/utf8"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// A key is read under a name a configuration gives, and sent to a URL the
// same configuration gives. A change that keeps the name and writes another
// URL sends the real key to whoever answers there. So the code that reads a
// secret says where it may go, and the secret carries that with it.
//
// A host is matched exactly, without wildcards: a host name as DNS writes
// it, a name in another script in its A-labels, or an address. Case does
// not count, one dot of the root is left out, and a port is no part of a
// host. The engine reads each, since an A-label is read with IDNA's tables,
// so every language takes and refuses the same entries.

// component is the engine's component that reads a host.
const component = "secret"

// NotAHost is the kind of a [*BoundError], in every language.
const NotAHost = "not_a_host"

// HostFault is what is wrong with a text that is no host on a list, by the
// name it has in every language. It says what is wrong and not what the
// text says: a text that is no host may be a whole URL, and a URL may carry
// a credential.
type HostFault string

// The faults.
const (
	// HostEmpty is a text that is empty, or only the root's dot.
	HostEmpty HostFault = "empty"
	// HostTooLong is a text longer than a name is.
	HostTooLong HostFault = "too_long"
	// HostEmptyLabel is a text with a label that is empty.
	HostEmptyLabel HostFault = "empty_label"
	// HostLabelTooLong is a text with a label longer than a label is.
	HostLabelTooLong HostFault = "label_too_long"
	// HostCharacter is a text that holds a character no host name does,
	// such as a `:`, a `/`, an `@` or a `*`.
	HostCharacter HostFault = "character"
	// HostHyphen is a text with a label that begins or ends with a hyphen.
	HostHyphen HostFault = "hyphen"
	// HostAddress is a text that is bracketed or ends in a number, as an
	// address does, and is not written as an address is.
	HostAddress HostFault = "address"
	// HostUnreached is a text with an A-label that writes no name a client
	// reaches, such as `xn--a`.
	HostUnreached HostFault = "unreached"
)

// refusal is the engine's failure an error of this package is read from.
type refusal = native.Refusal

// BoundError is an entry of the hosts a secret is bound to that is not a
// host on its own, of kind [NotAHost]. Neither it nor its message says the
// entry, which may be a URL that carries a credential.
type BoundError struct {
	refusal
	// Place is where the entry stands in the list, the first being 1.
	Place int
	// Reason is what is wrong with the entry.
	Reason HostFault
	// At is the byte of the entry the fault is at.
	At int
}

// counted is the whole number detail holds under name, as the engine
// writes one.
func counted(detail map[string]any, name string) int {
	number, _ := detail[name].(json.Number)
	whole, _ := number.Int64()
	return int(whole)
}

// unlisted is a refusal of the engine's to read a list of hosts as a
// [*BoundError], and any other failure as it is.
func unlisted(err error) error {
	var said *lunarlight.Error
	if !errors.As(err, &said) || said.Kind() != NotAHost {
		return err
	}
	detail := said.Detail()
	reason, _ := detail["reason"].(string)
	return &BoundError{
		refusal: native.Refused(said),
		Place:   counted(detail, "place"),
		Reason:  HostFault(reason),
		At:      counted(detail, "at"),
	}
}

// listed is hosts as the engine reads a list of them: each once in the
// form it is matched in, the names and then the addresses.
func listed(ctx context.Context, hosts []string) ([]string, error) {
	written := append([]string{}, hosts...)
	read, err := native.Run(ctx, component, func(f *native.Frame) ([]string, error) {
		return native.JSONOf[[]string](f, "lunarlight_secret_hosts", f.JSON(written))
	})
	if err != nil {
		return nil, unlisted(err)
	}
	return read, nil
}

// hostOf is the host text names, in the form it is matched in, and whether
// it names one: a text that is not UTF-8 names none, as the engine reads
// text alone.
func hostOf(ctx context.Context, text string) (string, bool, error) {
	if !utf8.ValidString(text) {
		return "", false, nil
	}
	type found struct {
		host string
		ok   bool
	}
	read, err := native.Run(ctx, component, func(f *native.Frame) (found, error) {
		host, ok, err := f.OptionalOf("lunarlight_secret_host", f.Text(text))
		return found{host: host, ok: ok}, err
	})
	if err != nil {
		return "", false, err
	}
	return read.host, read.ok, nil
}

// Bound is the only hosts a secret may be sent to, and whether it may go to
// them over plain `http`.
//
// It is made by the code that reads the secret, which knows the service the
// secret is for, and is carried by the secret from then on
// ([Secret.BoundTo]). The zero Bound, and one made of no hosts, lets the
// secret go nowhere: a list that came out empty is a mistake, and reading
// it as no list would let the secret go anywhere.
type Bound struct {
	hosts []string
	plain bool
}

// NewBound is the hosts hosts, each a host name or an address, reached over
// `https` alone. It refuses an entry that is not a host on its own with a
// [*BoundError]: one that is empty, or carries a scheme, a port, a path, a
// user or a `*`, or is neither a host name nor an address written as one
// is.
func NewBound(ctx context.Context, hosts ...string) (Bound, error) {
	read, err := listed(ctx, hosts)
	if err != nil {
		return Bound{}, err
	}
	return Bound{hosts: read}, nil
}

// OverPlain is the same hosts, reached over plain `http` as well as
// `https`: for a service on a network the caller trusts that serves no TLS,
// or a stand-in for one that listens on this machine in a test. Said here
// and nowhere else, so that a URL written with `http` where `https` was
// meant does not send the secret in the clear.
func (b Bound) OverPlain() Bound {
	return Bound{hosts: b.hosts, plain: true}
}

// Hosts is every host, in the form it is matched in: the names in the order
// of their bytes, then the addresses by their numbers, an IPv6 address in
// brackets.
func (b Bound) Hosts() []string {
	return append([]string{}, b.hosts...)
}

// TakesPlain answers whether the secret may go over plain `http`.
func (b Bound) TakesPlain() bool {
	return b.plain
}

// Narrowed is what both b and other let through: the hosts that are on both
// lists, over plain `http` only where both take it. It is the binding of a
// value made from two secrets, and of a secret bound a second time: a
// binding is narrowed and never widened.
func (b Bound) Narrowed(other Bound) Bound {
	both := []string{}
	for _, host := range b.hosts {
		if slices.Contains(other.hosts, host) {
			both = append(both, host)
		}
	}
	return Bound{hosts: both, plain: b.plain && other.plain}
}

// Admits answers whether a secret bound to these hosts may be sent to host,
// the host of a request's URL as it is written, over `https` where secure
// says so and over plain `http` otherwise. An empty host is a URL with no
// host that every reader of it finds. Where the engine cannot be asked, it
// admits nothing.
func (b Bound) Admits(ctx context.Context, host string, secure bool) bool {
	return misdirected(ctx, b, "", false, host, secure) == nil
}

// Equal answers whether other is the same hosts, over plain `http` where b
// is.
func (b Bound) Equal(other Bound) bool {
	return b.plain == other.plain && slices.Equal(b.hosts, other.hosts)
}

// String is the hosts, which are no secret.
func (b Bound) String() string {
	said := "bound to no host"
	if len(b.hosts) > 0 {
		said = "bound to " + strings.Join(b.hosts, ", ")
	}
	if b.plain {
		said += ", over plain http too"
	}
	return said
}

// MisdirectedKind is why a bound secret is not sent where a request would
// take it, by the name it has in every language.
type MisdirectedKind string

// The reasons.
const (
	// Hostless is a request whose URL has no host that every reader of it
	// finds, or one that is not written as a name or an address is.
	Hostless MisdirectedKind = "hostless"
	// Unlisted is a host that is not one the secret is bound to.
	Unlisted MisdirectedKind = "unlisted"
	// PlainHTTP is a host the secret is bound to, reached by a request
	// that is plain `http`, which the binding does not take.
	PlainHTTP MisdirectedKind = "plain"
)

// Misdirected is a request that would send a bound secret to a host it is
// not bound to, or in the clear, and so is not sent. It names the secret by
// the name its configuration gives it and the host in the form it is
// matched in, and holds no value, so it is an error that can be shown.
type Misdirected struct {
	reason MisdirectedKind
	secret string
	named  bool
	host   string
	hosted bool
}

// Reason is why the secret is not sent.
func (m *Misdirected) Reason() MisdirectedKind { return m.reason }

// Kind is the reason's name, the same in every language.
func (m *Misdirected) Kind() string { return string(m.reason) }

// Secret is the name of the secret, and whether it has one.
func (m *Misdirected) Secret() (string, bool) { return m.secret, m.named }

// Host is the host the request would have taken the secret to, in the form
// it is matched in, and whether the URL has one that can be read: what
// stands in a host's place where it has none is not shown.
func (m *Misdirected) Host() (string, bool) { return m.host, m.hosted }

// Error is the refusal in the words of the crate's catalog, with the name of
// the secret where it has one.
func (m *Misdirected) Error() string {
	var said string
	switch m.reason {
	case Hostless:
		said = misdirectedHostless()
	case Unlisted:
		said = misdirectedUnlisted(m.host)
	default:
		said = misdirectedPlain(m.host)
	}
	if m.named {
		return misdirectedNamed(said, m.secret)
	}
	return said
}

// refusedAsMisdirected is the kind the engine refuses a connection by that
// would take a secret it is lent where the secret is not bound to.
const refusedAsMisdirected = "misdirected"

// MisdirectedIn is the refusal of the engine's in err's chain to take a
// secret it was lent where the secret may not go, as [Secret.Misdirected]
// says of one, and false where err is none. What the egress and the trace
// package refuse so holds it in its chain, where errors.As finds it.
func MisdirectedIn(err error) (*Misdirected, bool) {
	var said *lunarlight.Error
	if !errors.As(err, &said) || said.Kind() != refusedAsMisdirected {
		return nil, false
	}
	detail := said.Detail()
	reason, _ := detail["reason"].(string)
	name, named := detail["secret"].(string)
	host, hosted := detail["host"].(string)
	return &Misdirected{reason: MisdirectedKind(reason), secret: name, named: named, host: host, hosted: hosted}, true
}

// misdirected is why the secret named name, where named says it has a name,
// and bound to bound may not be sent to host, or nil where it may: the one
// judgement every check of a bound secret makes. The host is read first, so
// a request over plain `http` to a host that is not listed is refused for
// the host. A failure of the engine to read the host is answered as it is,
// so the secret is not sent then either.
func misdirected(ctx context.Context, bound Bound, name string, named bool, host string, secure bool) error {
	read, hosted, err := hostOf(ctx, host)
	if err != nil {
		return err
	}
	if !hosted {
		return &Misdirected{reason: Hostless, secret: name, named: named}
	}
	if !slices.Contains(bound.hosts, read) {
		return &Misdirected{reason: Unlisted, secret: name, named: named, host: read, hosted: true}
	}
	if secure || bound.plain {
		return nil
	}
	return &Misdirected{reason: PlainHTTP, secret: name, named: named, host: read, hosted: true}
}

// Carried is a bound secret that something carries, by its name and its
// hosts alone: what a request keeps of a secret written into a part of it
// that holds no secret as a value of its own, such as a body that is bytes.
// It holds no value, so it can be shown.
type Carried struct {
	name  string
	named bool
	bound Bound
}

// Name is the name the secret's configuration gives it, and whether it has
// one.
func (c Carried) Name() (string, bool) { return c.name, c.named }

// Bound is the hosts the secret may be sent to.
func (c Carried) Bound() Bound { return c.bound }

// Misdirected is why the secret may not be sent to host over `https`, where
// secure says so, or plain `http`, or nil where it may, as
// [Secret.Misdirected] answers for the secret itself.
func (c Carried) Misdirected(ctx context.Context, host string, secure bool) error {
	return misdirected(ctx, c.bound, c.name, c.named, host, secure)
}

// OnlyTo is the same secret, sent only to hosts, each a host name or an
// address, over `https`: said by the code that reads the secret, which
// knows the service it is for, so that a URL changed in the configuration
// cannot take the secret elsewhere. A secret bound before is narrowed, as
// [Secret.BoundTo] narrows it. An entry that is not a host on its own is
// refused with a [*BoundError], which names its place and never the entry.
func (s Secret) OnlyTo(ctx context.Context, hosts ...string) (Secret, error) {
	bound, err := NewBound(ctx, hosts...)
	if err != nil {
		return Secret{}, err
	}
	return s.BoundTo(bound), nil
}

// BoundTo is the same secret, sent only where bound lets it go, and only
// where what it was bound to before lets it go too: a secret bound a second
// time is narrowed, and nothing widens a binding or takes it off. When it
// expires is kept.
func (s Secret) BoundTo(bound Bound) Secret {
	if s.bound != nil {
		bound = s.bound.Narrowed(bound)
	}
	s.bound = &bound
	return s
}

// Bound is the hosts it may be sent to, and whether it is bound to any. A
// secret bound to none may be sent anywhere.
func (s Secret) Bound() (Bound, bool) {
	if s.bound == nil {
		return Bound{}, false
	}
	return *s.bound, true
}

// Derived is a secret whose value is value, made from this one: its
// encoding, a signature made with it or the text it is written into. It
// keeps this secret's name, so whatever shows the value names the secret it
// came from, and the hosts this secret is bound to, so what is made from a
// bound secret goes where the secret may and nowhere else. When this secret
// expires is not kept: what is made from it is good for as long as its own
// maker says.
func (s Secret) Derived(value string) Secret {
	return Secret{name: s.name, named: s.named, bound: s.bound, value: held(value)}
}

// Carried is the secret as something that holds its value in bytes of its
// own carries it: its name and its hosts, without its value, and whether it
// is bound to any hosts, since there is nothing to hold it to where it is
// not.
func (s Secret) Carried() (Carried, bool) {
	if s.bound == nil {
		return Carried{}, false
	}
	return Carried{name: s.name, named: s.named, bound: *s.bound}, true
}

// Misdirected is why the secret may not be sent to host, the host of a
// request's URL as it is written, over `https` where secure says so and
// over plain `http` otherwise; or nil where it may, as it always may where
// it is bound to no hosts. An empty host is a URL with no host that every
// reader of it finds, which a bound secret is not sent to.
//
// A refusal is a [*Misdirected], which names the secret and the host, and
// never the value. Any other error is the engine failing to read the host,
// and the secret is not sent then either.
func (s Secret) Misdirected(ctx context.Context, host string, secure bool) error {
	if s.bound == nil {
		return nil
	}
	return misdirected(ctx, *s.bound, s.name, s.named, host, secure)
}

// Carried is the bound secrets of the text, each by its name and its hosts
// alone, in their order: what a request keeps of a text it writes out as
// bytes, so that the bytes are held to where their secrets may go.
func (t Text) Carried() []Carried {
	var carried []Carried
	for _, segment := range t.segments {
		if held, ok := segment.secret.Carried(); ok {
			carried = append(carried, held)
		}
	}
	return carried
}

// Bound is where the whole text may be sent, and whether any of its secrets
// is bound: what every bound secret in it lets through, narrowed to what
// all of them do. A text none of whose secrets is bound may go anywhere. It
// is the binding of a secret made from the whole text, as [Text.Whole] and
// [Text.Derived] make one.
func (t Text) Bound() (Bound, bool) {
	carried := t.Carried()
	if len(carried) == 0 {
		return Bound{}, false
	}
	bound := carried[0].bound
	for _, held := range carried[1:] {
		bound = bound.Narrowed(held.bound)
	}
	return bound, true
}

// Whole is the whole text as one secret: its plain pieces and the values of
// its secrets, under the name and held to the hosts that [Text.Derived]
// gives what is made from it. It is for a text no part of which may be
// shown, such as an address whose path is a credential too.
func (t Text) Whole() Secret {
	return t.Derived(t.Expose())
}

// Derived is a secret whose value is value, made from the whole text, such
// as a URL spelled again. It is held to the hosts every bound secret of the
// text may go to, so what is made from the text goes where the text may and
// nowhere else.
//
// It keeps the name of the one bound secret of the text, so that a refusal
// still says which secret it is, and where none is bound the name of the one
// secret. Of several, no one name is the right one, and it has none. When a
// secret of the text expires is not kept, as [Secret.Derived] does not keep
// it.
func (t Text) Derived(value string) Secret {
	made := New(value)
	bound, isBound := t.Bound()
	naming := t.Secrets()
	if isBound {
		naming = slices.DeleteFunc(naming, func(held Secret) bool { return held.bound == nil })
		made.bound = &bound
	}
	if len(naming) == 1 {
		made.name, made.named = naming[0].name, naming[0].named
	}
	return made
}
