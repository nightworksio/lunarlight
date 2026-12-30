package webhook

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"maps"
	"net/http"
	"slices"
	"strconv"
	"strings"
	"sync"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// component is the name the engine carries this package's engine by.
const component = "webhook"

// vendors is the vendors whose schemes the engine knows, by name, as the
// engine names them: none until it is first asked, so a vendor the engine
// gains is named here with no edit.
var vendors struct {
	sync.Mutex
	names []string
}

// Vendors is the vendors whose schemes the engine knows, by name. The
// engine is asked once, and again where it could not answer.
func Vendors(ctx context.Context) ([]string, error) {
	vendors.Lock()
	defer vendors.Unlock()
	if vendors.names == nil {
		names, err := native.Run(ctx, component, func(f *native.Frame) ([]string, error) {
			if _, err := f.Call("lunarlight_webhook_vendors", f.OutBuffer()); err != nil {
				return nil, err
			}
			names := []string{}
			return names, f.TakeJSON(&names)
		})
		if err != nil {
			return nil, err
		}
		vendors.names = names
	}
	return slices.Clone(vendors.names), nil
}

// MostSignatures is the most signatures of one delivery that are tried,
// and the most a caller may let one carry.
const MostSignatures = 16

// MostTolerance is the most a caller may let a signed time differ from
// now, to either side.
const MostTolerance = 20 * time.Minute

// Reason is why a delivery or a token is refused, by the name every
// language shares.
type Reason string

// The reasons, in the crate's order.
const (
	// Missing: the delivery carries no {what}.
	Missing Reason = "missing"
	// Repeated: the delivery carries {what} more than once.
	Repeated Reason = "repeated"
	// Malformed: the delivery's {what} is not in its form.
	Malformed Reason = "malformed"
	// WrongSignature: no key verifies the delivery.
	WrongSignature Reason = "wrong_signature"
	// OutsideTolerance: the delivery's time is not accepted: it {timing}.
	OutsideTolerance Reason = "outside_tolerance"
	// Replayed: the delivery was accepted before.
	Replayed Reason = "replayed"
	// Unidentified: nothing signed in the delivery says which delivery it
	// is.
	Unidentified Reason = "unidentified"
	// Unkept: whether the delivery was accepted before could not be kept:
	// {reason}.
	Unkept Reason = "unkept"
	// NoKey: there is no key to verify the delivery with.
	NoKey Reason = "no_key"
	// UnusableKey: a key is not written the way this vendor writes its
	// keys.
	UnusableKey Reason = "unusable_key"
	// UnknownKey: the delivery names a key that is not known here.
	UnknownKey Reason = "unknown_key"
	// Unaddressed: the vendor signs the address it sends to, which was not
	// given.
	Unaddressed Reason = "unaddressed"
	// Algorithm: the token is signed with an algorithm that is not
	// accepted.
	Algorithm Reason = "algorithm"
	// Critical: the token marks a member of its header as critical, an
	// extension that is not understood.
	Critical Reason = "critical"
	// UnfitKey: the key the token names is not one for its algorithm, or
	// is shorter than the RSA keys the rules take.
	UnfitKey Reason = "unfit_key"
	// WrongIssuer: the token was issued by someone else.
	WrongIssuer Reason = "wrong_issuer"
	// WrongAudience: the token was issued for someone else.
	WrongAudience Reason = "wrong_audience"
	// WrongAccount: the token was issued to another account.
	WrongAccount Reason = "wrong_account"
	// WrongNonce: the token was issued for another sign-in.
	WrongNonce Reason = "wrong_nonce"
	// StaleSignIn: the token says the user signed in longer ago than is
	// accepted.
	StaleSignIn Reason = "stale_sign_in"
	// WrongClaim: the token carries no accepted value of the claim {what}.
	WrongClaim Reason = "wrong_claim"
)

// reasons is every reason, in the crate's order.
var reasons = []Reason{
	Missing, Repeated, Malformed, WrongSignature, OutsideTolerance, Replayed, Unidentified, Unkept,
	NoKey, UnusableKey, UnknownKey, Unaddressed, Algorithm, Critical, UnfitKey, WrongIssuer,
	WrongAudience, WrongAccount, WrongNonce, StaleSignIn, WrongClaim,
}

// Reasons is every reason, in the crate's order.
func Reasons() []Reason { return slices.Clone(reasons) }

// Timing is which time of a delivery or a token is not accepted.
type Timing string

// The timings, in the crate's order.
const (
	// Expired: it was signed too long ago, or has expired.
	Expired Timing = "expired"
	// NotYet: it is not valid yet.
	NotYet Timing = "not_yet"
	// IssuedAhead: it was signed or issued ahead of this clock.
	IssuedAhead Timing = "issued_ahead"
	// Backward: it expires before it was issued.
	Backward Timing = "backward"
	// TooLong: it is valid for longer than is accepted.
	TooLong Timing = "too_long"
	// NoExpiry: it says no time it expires.
	NoExpiry Timing = "no_expiry"
	// NoIssue: it says no time it was issued.
	NoIssue Timing = "no_issue"
	// NotWhole: it says a time that is not a whole number of seconds from
	// 1970.
	NotWhole Timing = "not_whole"
)

// Timings is every timing, in the crate's order.
func Timings() []Timing {
	return []Timing{Expired, NotYet, IssuedAhead, Backward, TooLong, NoExpiry, NoIssue, NotWhole}
}

// RefusedError is a delivery or a token that is not accepted, by its
// Reason; What names the header or the claim it is about, and Timing which
// time is not accepted, each empty where it says none. The message is the
// engine's, and quotes no key and no signature.
type RefusedError struct {
	said *lunarlight.Error
	// Reason is why.
	Reason Reason
	// What is the header or the claim it is about.
	What string
	// Timing is which time is not accepted.
	Timing Timing
	// cause is what a store said where a delivery could not be kept.
	cause error
}

// Kind is the reason's name, which every language shares.
func (e *RefusedError) Kind() string { return string(e.Reason) }

// Error is the message.
func (e *RefusedError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from, and what a
// store said where a delivery could not be kept.
func (e *RefusedError) Unwrap() []error {
	if e.cause == nil {
		return []error{e.said}
	}
	return []error{e.said, e.cause}
}

// UnsignedError is a delivery that is not signed: by its kind, `presented`
// for a scheme that is a token presented rather than a signature,
// `wrong_key` or `unusable_key` for a key the scheme does not sign with,
// and `unaddressed` where the scheme signs an address that was not given.
type UnsignedError struct {
	said *lunarlight.Error
}

// Kind is why it is not signed.
func (e *UnsignedError) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *UnsignedError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *UnsignedError) Unwrap() error { return e.said }

// refused is a refusal of the engine's as a [*RefusedError], and any
// other failure as it is.
func refused(err, cause error) error {
	var said *lunarlight.Error
	if !errors.As(err, &said) || !slices.Contains(reasons, Reason(said.Kind())) {
		return err
	}
	detail := said.Detail()
	what, _ := detail["what"].(string)
	timing, _ := detail["timing"].(string)
	return &RefusedError{said: said, Reason: Reason(said.Kind()), What: what, Timing: Timing(timing), cause: cause}
}

// unsigned is a refusal to sign as an [*UnsignedError].
func unsigned(err error) error {
	var said *lunarlight.Error
	if !errors.As(err, &said) {
		return err
	}
	switch said.Kind() {
	case lunarlight.Request, lunarlight.Unanswered, lunarlight.Fault:
		return err
	default:
		return &UnsignedError{said: said}
	}
}

// instant is moment as the engine reads one, RFC 3339 to the nanosecond.
func instant(moment time.Time) string {
	return moment.Format(time.RFC3339Nano)
}

// told is the instant clock tells, as the engine reads one, and the
// instant the host's clock tells where clock is nil. Every check calls it
// once, so that one check judges every time it holds by one instant.
func told(clock func() time.Time) string {
	if clock == nil {
		return instant(time.Now())
	}
	return instant(clock())
}

// Header is one header of a delivery, as it arrived: a delivery may carry
// a header more than once, and its order is kept.
type Header struct {
	Name  string
	Value string
}

// String names the header by its name and the length of its value, which
// may be a signature or a token. Its JSON is the two as they are, for
// whoever keeps a delivery to verify it later.
func (h Header) String() string {
	return "Header(" + h.Name + ", " + strconv.Itoa(len(h.Value)) + " bytes)"
}

// GoString is as String.
func (h Header) GoString() string { return h.String() }

// Format writes String, whatever the verb.
func (h Header) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, h.String()) }

// LogValue is String.
func (h Header) LogValue() slog.Value { return slog.StringValue(h.String()) }

// HeadersOf is the headers of an http.Header, each value of a name in its
// order and the names in the order of their text: an http.Header keeps no
// order between names, which no scheme reads.
func HeadersOf(header http.Header) []Header {
	var headers []Header
	for _, name := range slices.Sorted(maps.Keys(header)) {
		for _, value := range header[name] {
			headers = append(headers, Header{Name: name, Value: value})
		}
	}
	return headers
}

// written is headers as the engine reads them: a list of pairs, but the
// value of an Authorization header, a credential, which is added to
// secrets and written as the piece that names its place.
func written(headers []Header, secrets *[]secret.Secret) [][2]any {
	pairs := make([][2]any, 0, len(headers))
	for _, header := range headers {
		if strings.EqualFold(header.Name, "authorization") {
			held := []map[string]any{{"secret": lend.Place(secret.New(header.Value), secrets)}}
			pairs = append(pairs, [2]any{header.Name, held})
		} else {
			pairs = append(pairs, [2]any{header.Name, header.Value})
		}
	}
	return pairs
}

// Key is a shared key a delivery is signed with, as its vendor writes its
// keys, with the id a scheme that names its keys gives it. It is shown as
// the secret it was made from, and nothing prints the key.
type Key struct {
	secret.Held
	id    string
	named bool
}

// NewKey is the key held.
func NewKey(held secret.Secret) Key {
	return Key{Held: secret.Hold(held)}
}

// NewKeyWithID is the key held, which the scheme names id.
func NewKeyWithID(held secret.Secret, id string) Key {
	return Key{Held: secret.Hold(held), id: id, named: true}
}

// ID is what the scheme names the key by, where it names one.
func (k Key) ID() (string, bool) { return k.id, k.named }

// signing is the key as the engine is handed one, its secret added to
// secrets and named by its place.
func (k Key) signing(secrets *[]secret.Secret) map[string]any {
	written := map[string]any{"secret": lend.Place(k.ExposeSecret(), secrets)}
	if k.named {
		written["id"] = k.id
	}
	return written
}

// PrivateKey is the PEM of a private key a delivery is signed with, for a
// scheme that signs with one, with the id the scheme names it by. It is
// shown as the secret it was made from.
type PrivateKey struct {
	secret.Held
	id    string
	named bool
}

// NewPrivateKey is the key whose PEM is pem.
func NewPrivateKey(pem secret.Secret) PrivateKey {
	return PrivateKey{Held: secret.Hold(pem)}
}

// NewPrivateKeyWithID is the key whose PEM is pem, which the scheme names
// id.
func NewPrivateKeyWithID(pem secret.Secret, id string) PrivateKey {
	return PrivateKey{Held: secret.Hold(pem), id: id, named: true}
}

// ID is what the scheme names the key by, where it names one.
func (k PrivateKey) ID() (string, bool) { return k.id, k.named }

// signing is the key as the engine is handed one, its PEM added to
// secrets and named by its place.
func (k PrivateKey) signing(secrets *[]secret.Secret) map[string]any {
	written := map[string]any{"pem": lend.Place(k.ExposeSecret(), secrets)}
	if k.named {
		written["id"] = k.id
	}
	return written
}

// Signer is a key a delivery is signed with: a [Key] or a [PrivateKey].
type Signer interface {
	signing(secrets *[]secret.Secret) map[string]any
}

// Scheme is a scheme of one's own, for a sender no vendor of [Vendors]
// describes.
type Scheme struct {
	written map[string]any
}

// BodyScheme is an HMAC of the body in header, after prefix, with hash,
// `sha1` or `sha256`, written in encoding, `hex` or `base64`.
func BodyScheme(header, prefix, hash, encoding string) Scheme {
	return Scheme{written: map[string]any{"kind": "body", "header": header, "prefix": prefix, "hash": hash, "encoding": encoding}}
}

// StampedScheme is a signed time and signatures in header, as `t=…,v1=…`,
// its signatures named label, or `v1` where it is empty.
func StampedScheme(header, label string) Scheme {
	written := map[string]any{"kind": "stamped", "header": header}
	if label != "" {
		written["label"] = label
	}
	return Scheme{written: written}
}

// TokenScheme is a token presented in header, compared with the key.
func TokenScheme(header string) Scheme {
	return Scheme{written: map[string]any{"kind": "token", "header": header}}
}

// Seen is the caller's store of the deliveries it accepted. Each method
// is handed the context of the call that asks it, for its deadline.
type Seen interface {
	// Insert remembers id until until, and answers whether it is new: false
	// where it was held already. Looking and remembering are one step,
	// such as an insert that a unique key refuses: with two, two copies
	// that arrive together are both new. A store that fails answers an
	// error, and the delivery is refused as [Unkept].
	Insert(ctx context.Context, id string, until time.Time) (bool, error)
	// Release forgets id, so that the next delivery that carries it is
	// new: one whose handling failed, which its sender sends again. An id
	// it does not hold is forgotten already. A store that fails answers an
	// error.
	Release(ctx context.Context, id string) error
}

// Verified is a delivery that is its vendor's: the scheme it was checked
// under, what proved it, `signed` or `presented`, the delivery's id where
// something signed says which it is, the instant until which its signed
// time is accepted, the id of the key that held, and the SHA-256 of the
// body it was checked with, which a reader holds what it reads to.
type Verified struct {
	handle *native.Handle
	scheme string
	proof  string
	id     *string
	until  *time.Time
	key    *string
	digest *string
}

// verified is the delivery the call that wrote OutHandle answers, with
// what proved it.
func verified(f *native.Frame) (*Verified, error) {
	handle, err := f.TakeHandle("lunarlight_verified_free")
	if err != nil {
		return nil, err
	}
	if handle == nil {
		return nil, native.Fault("the engine answered no delivery")
	}
	if _, err := f.Call("lunarlight_verified_proven", f.Handle(handle), f.OutBuffer()); err != nil {
		f.Free(handle)
		return nil, err
	}
	made, err := proven(f, handle)
	if err != nil {
		f.Free(handle)
		return nil, err
	}
	return made, nil
}

// proven is the delivery handle holds, with what proved it as the call
// that wrote OutBuffer answers it.
func proven(f *native.Frame, handle *native.Handle) (*Verified, error) {
	var said struct {
		Scheme string  `json:"scheme"`
		Proof  string  `json:"proof"`
		ID     *string `json:"id"`
		Until  *string `json:"until"`
		Key    *string `json:"key"`
		Digest *string `json:"digest"`
	}
	if err := f.TakeJSON(&said); err != nil {
		return nil, err
	}
	made := &Verified{handle: handle, scheme: said.Scheme, proof: said.Proof, id: said.ID, key: said.Key, digest: said.Digest}
	if said.Until != nil {
		until, err := time.Parse(time.RFC3339Nano, *said.Until)
		if err != nil {
			return nil, native.Fault("the engine wrote an instant that is not RFC 3339")
		}
		made.until = &until
	}
	return made, nil
}

// Scheme is the name of the scheme it was checked under: a vendor's of the
// catalogue, the header of a scheme the caller described, or `openid` for
// a token. A reader that takes one service's deliveries alone asks it: a
// delivery whose proof was presented names no id, and nothing else tells
// one service's credential from another's.
func (v *Verified) Scheme() string { return v.scheme }

// Proof is what proved it: `signed` or `presented`.
func (v *Verified) Proof() string { return v.proof }

// ID is which delivery it is, where something signed says so.
func (v *Verified) ID() (string, bool) {
	if v.id == nil {
		return "", false
	}
	return *v.id, true
}

// Until is until when its signed time is accepted, where something signed
// a time.
func (v *Verified) Until() (time.Time, bool) {
	if v.until == nil {
		return time.Time{}, false
	}
	return *v.until, true
}

// Key is the id of the key that held, where the caller gave it one. An
// application that takes one vendor's deliveries for several of its
// accounts tells them apart by it.
func (v *Verified) Key() (string, bool) {
	if v.key == nil {
		return "", false
	}
	return *v.key, true
}

// Digest is the SHA-256 of the body it was checked with, in lower-case hex,
// where a body was checked: a token covers none. A reader holds the bytes it
// reads to it, so that what it reads is what was checked.
func (v *Verified) Digest() (string, bool) {
	if v.digest == nil {
		return "", false
	}
	return *v.digest, true
}

// Close frees the delivery now, rather than when it is no longer reached.
func (v *Verified) Close() { v.handle.Close() }

// Once is the delivery, unless seen, asked in ctx, was told of it before.
// It is remembered until until, and never for less long than its signed
// time is accepted. What it answers holds the same delivery as v: closing
// either closes both.
//
// It refuses, with a [*RefusedError], a delivery the store held as
// [Replayed], one nothing says which delivery it is of as [Unidentified],
// and one the store failed to keep as [Unkept], which unwraps to what the
// store said.
func (v *Verified) Once(ctx context.Context, seen Seen, until time.Time) (*Verified, error) {
	var failed error
	ask := func(question []byte) ([]byte, error) {
		var asked struct {
			ID    string `json:"id"`
			Until string `json:"until"`
		}
		if err := native.Unmarshal(question, &asked); err != nil {
			return nil, err
		}
		at, err := time.Parse(time.RFC3339Nano, asked.Until)
		if err != nil {
			return nil, native.Fault("the engine asked of an instant that is not RFC 3339")
		}
		fresh, err := seen.Insert(ctx, asked.ID, at)
		if err != nil {
			// What a store says of its failure is never quoted.
			failed = err
			return native.Marshal(map[string]string{"error": string(Unkept)})
		}
		return native.Marshal(map[string]bool{"ok": fresh})
	}
	once, err := native.Run(ctx, component, func(f *native.Frame) (*Verified, error) {
		status, err := f.Call("lunarlight_verified_once", f.Handle(v.handle), f.Text(instant(until)), f.OutBuffer(), f.OutTask())
		if err != nil {
			return nil, err
		}
		if _, err := f.Asked(status, f.OutBuffer(), ask); err != nil {
			return nil, err
		}
		return proven(f, v.handle)
	})
	if err != nil {
		return nil, refused(err, failed)
	}
	return once, nil
}

// Release forgets the delivery in seen, asked in ctx, which [Verified.Once]
// remembered, so that its sender's next attempt is accepted: for a delivery
// whose handling failed before anything it did was kept. One that names no id
// was never remembered, and seen is asked nothing.
//
// It refuses, with a [*RefusedError], a release the store failed as
// [Unkept], which unwraps to what the store said; the delivery may still
// be remembered.
func (v *Verified) Release(ctx context.Context, seen Seen) error {
	var failed error
	ask := func(question []byte) ([]byte, error) {
		var asked struct {
			ID string `json:"id"`
		}
		if err := native.Unmarshal(question, &asked); err != nil {
			return nil, err
		}
		if err := seen.Release(ctx, asked.ID); err != nil {
			// What a store says of its failure is never quoted.
			failed = err
			return native.Marshal(map[string]string{"error": string(Unkept)})
		}
		return native.Marshal(map[string]any{"ok": nil})
	}
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		status, err := f.Call("lunarlight_verified_release", f.Handle(v.handle), f.OutBuffer(), f.OutTask())
		if err != nil {
			return struct{}{}, err
		}
		if _, err := f.Asked(status, f.OutBuffer(), ask); err != nil {
			return struct{}{}, err
		}
		var released any
		return struct{}{}, f.TakeJSON(&released)
	})
	return refused(err, failed)
}

// Delivery is a delivery as it arrived: its Body and Headers, verified by
// the scheme of Vendor or Scheme, one of them set, with one of Keys, at the
// instant Clock tells: the host's clock, where it is nil. Method and URL
// are what it was sent to, for a vendor that signs them too.
//
// Tolerance, where it is set, is how far a signed time is accepted from
// that instant in place of the scheme's own, counted in whole seconds,
// from none to [MostTolerance]: one below none is none, and one past the
// bound the bound. MostSignatures, where it is set, refuses a delivery that carries
// more signatures than it as [Malformed], before any is checked, from one
// to [MostSignatures]: one below one is one, and one past the bound the
// bound. Where it is nil, the first [MostSignatures] are tried and the
// rest passed over.
type Delivery struct {
	Body           []byte
	Headers        []Header
	Keys           []Key
	Clock          func() time.Time
	Vendor         string
	Scheme         *Scheme
	Method         string
	URL            string
	Tolerance      *time.Duration
	MostSignatures *int
}

// String names the delivery by its vendor, the names of its headers, and
// the method and the URL it was sent to, the URL without its credentials:
// a webhook's often has a secret in it. Its body is shown by its length.
func (d Delivery) String() string {
	names := make([]string, 0, len(d.Headers))
	for _, header := range d.Headers {
		names = append(names, header.Name)
	}
	return "Delivery(" + shown(d.Vendor, d.Method, d.URL, d.Body) + ", [" + strings.Join(names, " ") + "])"
}

// GoString is as String.
func (d Delivery) GoString() string { return d.String() }

// Format writes String, whatever the verb.
func (d Delivery) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, d.String()) }

// MarshalJSON writes String.
func (d Delivery) MarshalJSON() ([]byte, error) { return json.Marshal(d.String()) }

// LogValue is String.
func (d Delivery) LogValue() slog.Value { return slog.StringValue(d.String()) }

// shown is what a delivery's String says of the vendor, the method, the URL
// and the body of one.
func shown(vendor, method, url string, body []byte) string {
	said := []string{strconv.Itoa(len(body)) + " bytes"}
	if sent := strings.TrimSpace(method + " " + secret.WithoutCredentials(url)); sent != "" {
		said = slices.Insert(said, 0, sent)
	}
	if vendor != "" {
		said = slices.Insert(said, 0, vendor)
	}
	return strings.Join(said, ", ")
}

// Verify is the delivery, verified. It refuses one that is not its
// vendor's with a [*RefusedError].
func Verify(ctx context.Context, delivery Delivery) (*Verified, error) {
	var secrets []secret.Secret
	keys := make([]map[string]any, 0, len(delivery.Keys))
	for _, key := range delivery.Keys {
		keys = append(keys, key.signing(&secrets))
	}
	request := map[string]any{"headers": written(delivery.Headers, &secrets), "keys": keys, "now": told(delivery.Clock)}
	if delivery.Vendor != "" {
		request["vendor"] = delivery.Vendor
	}
	if delivery.Scheme != nil {
		request["scheme"] = delivery.Scheme.written
	}
	if delivery.Method != "" {
		request["method"] = delivery.Method
	}
	if delivery.URL != "" {
		request["url"] = delivery.URL
	}
	if delivery.Tolerance != nil {
		request["tolerance"] = int64(*delivery.Tolerance / time.Second)
	}
	if delivery.MostSignatures != nil {
		request["most_signatures"] = *delivery.MostSignatures
	}
	made, err := native.Run(ctx, component, func(f *native.Frame) (*Verified, error) {
		if _, err := f.Call("lunarlight_webhook_verify", f.JSON(request), f.Bytes(delivery.Body), lend.Secrets(f, secrets), f.OutHandle()); err != nil {
			return nil, err
		}
		return verified(f)
	})
	if err != nil {
		return nil, refused(err, nil)
	}
	return made, nil
}

// Signing is what [Sign] signs: a delivery of Body at At, as the scheme of
// Vendor or Scheme signs one, with Key. ID is the delivery's own, for a
// scheme that signs one, and Method and URL what it is sent to, for a
// scheme that signs them; each is left out where it is empty.
type Signing struct {
	Body   []byte
	Key    Signer
	At     time.Time
	Vendor string
	Scheme *Scheme
	ID     string
	Method string
	URL    string
}

// String names what is signed as [Delivery.String] names a delivery, and
// nothing of the key.
func (s Signing) String() string {
	return "Signing(" + shown(s.Vendor, s.Method, s.URL, s.Body) + ")"
}

// GoString is as String.
func (s Signing) GoString() string { return s.String() }

// Format writes String, whatever the verb.
func (s Signing) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, s.String()) }

// MarshalJSON writes String.
func (s Signing) MarshalJSON() ([]byte, error) { return json.Marshal(s.String()) }

// LogValue is String.
func (s Signing) LogValue() slog.Value { return slog.StringValue(s.String()) }

// Sign is the headers that sign the delivery. It refuses, with an
// [*UnsignedError], where the scheme does not sign with the key, or signs
// nothing.
func Sign(ctx context.Context, signing Signing) ([]Header, error) {
	if signing.Key == nil {
		return nil, lunarlight.NewError(lunarlight.Request, "a delivery is signed with a key", nil)
	}
	var secrets []secret.Secret
	request := map[string]any{"key": signing.Key.signing(&secrets), "at": instant(signing.At)}
	for name, value := range map[string]string{"vendor": signing.Vendor, "id": signing.ID, "method": signing.Method, "url": signing.URL} {
		if value != "" {
			request[name] = value
		}
	}
	if signing.Scheme != nil {
		request["scheme"] = signing.Scheme.written
	}
	pairs, err := native.Run(ctx, component, func(f *native.Frame) ([][2]string, error) {
		if _, err := f.Call("lunarlight_webhook_sign", f.JSON(request), f.Bytes(signing.Body), lend.Secrets(f, secrets), f.OutBuffer()); err != nil {
			return nil, err
		}
		var pairs [][2]string
		return pairs, f.TakeJSON(&pairs)
	})
	if err != nil {
		return nil, unsigned(err)
	}
	headers := make([]Header, 0, len(pairs))
	for _, pair := range pairs {
		headers = append(headers, Header{Name: pair[0], Value: pair[1]})
	}
	return headers, nil
}
