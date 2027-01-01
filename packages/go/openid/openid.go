package openid

import (
	"context"
	"encoding/json"
	"errors"
	"maps"
	"slices"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// component is the name the engine carries this package's engine by.
const component = "openid"

// Reason is why a token is refused, by the name every language shares.
type Reason string

// The reasons, in the crate's order.
const (
	// Malformed: the {what} is not in its form.
	Malformed Reason = "malformed"
	// WrongSignature: no key verifies the token.
	WrongSignature Reason = "wrong_signature"
	// OutsideTolerance: the token's time is not accepted: it {timing}.
	OutsideTolerance Reason = "outside_tolerance"
	// UnusableKey: a key is not written the way the issuer's keys are
	// written.
	UnusableKey Reason = "unusable_key"
	// UnknownKey: the token names a key that is not known here.
	UnknownKey Reason = "unknown_key"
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
	Malformed, WrongSignature, OutsideTolerance, UnusableKey, UnknownKey, Algorithm, Critical,
	UnfitKey, WrongIssuer, WrongAudience, WrongNonce, StaleSignIn, WrongClaim,
}

// Reasons is every reason, in the crate's order.
func Reasons() []Reason { return slices.Clone(reasons) }

// Timing is which time of a token is not accepted.
type Timing string

// The timings, in the crate's order.
const (
	// Expired: it has expired.
	Expired Timing = "expired"
	// NotYet: it is not valid yet.
	NotYet Timing = "not_yet"
	// IssuedAhead: it was issued ahead of this clock.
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

// RefusedError is a token that is not accepted, by its Reason; What names
// the part or the claim it is about, and Timing which time is not
// accepted, each empty where it says none. The message is the engine's,
// and quotes no token and no key.
type RefusedError struct {
	said *lunarlight.Error
	// Reason is why.
	Reason Reason
	// What is the part or the claim it is about.
	What string
	// Timing is which time is not accepted.
	Timing Timing
}

// Kind is the reason's name, which every language shares.
func (e *RefusedError) Kind() string { return string(e.Reason) }

// Error is the message.
func (e *RefusedError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *RefusedError) Unwrap() error { return e.said }

// refused is a refusal of the engine's as a [*RefusedError], and any other
// failure as it is.
func refused(err error) error {
	var said *lunarlight.Error
	if !errors.As(err, &said) || !slices.Contains(reasons, Reason(said.Kind())) {
		return err
	}
	detail := said.Detail()
	what, _ := detail["what"].(string)
	timing, _ := detail["timing"].(string)
	return &RefusedError{said: said, Reason: Reason(said.Kind()), What: what, Timing: Timing(timing)}
}

// told is the instant clock tells, as the engine reads one, RFC 3339 to
// the nanosecond, and the instant the host's clock tells where clock is
// nil. Every check calls it once, so that one check judges every time it
// holds by one instant.
func told(clock func() time.Time) string {
	if clock == nil {
		return time.Now().Format(time.RFC3339Nano)
	}
	return clock().Format(time.RFC3339Nano)
}

// Rules is what a token is held to: one of Issuers issued it for one of
// Audiences. Profile is `id_token`, where it is empty, or `jwt` for a
// bearer token that need not name `sub` or `iat`; a rule that is empty or
// nil is the engine's own; the durations are counted in whole seconds.
// What narrows the tokens that are accepted is stated by a method, which
// takes a value: a nil or an empty field would leave out a rule that was
// meant, and nobody would hear of it. The rules name no time: a check
// reads it from its clock, so one set of rules holds every token.
type Rules struct {
	Issuers       []string
	Audiences     []string
	Profile       string
	RequireHashes bool
	Algorithms    []string
	Leeway        *time.Duration
	FewestRSABits *uint64

	party, nonce      *string
	accessToken, code *secret.Secret
	maxAge, lifetime  *time.Duration
	claims            map[string]string
}

// WithParty is the rules, and that the token is for party as well.
func (r Rules) WithParty(party string) Rules {
	r.party = &party
	return r
}

// WithNonce is the rules, and that the token answers the sign-in that was
// asked for with nonce. An empty one is held to as any other is, so a
// nonce a session has lost refuses every token.
func (r Rules) WithNonce(nonce string) Rules {
	r.nonce = &nonce
	return r
}

// WithAccessToken is the rules, and that the token's hash is held to the
// access token issued with it.
func (r Rules) WithAccessToken(token secret.Secret) Rules {
	r.accessToken = &token
	return r
}

// WithCode is the rules, and that the token's hash is held to the code
// issued with it.
func (r Rules) WithCode(code secret.Secret) Rules {
	r.code = &code
	return r
}

// WithMaxAge is the rules, and that the user signed in no longer than age
// ago.
func (r Rules) WithMaxAge(age time.Duration) Rules {
	r.maxAge = &age
	return r
}

// WithLifetime is the rules, and that the token is valid for no longer
// than lifetime.
func (r Rules) WithLifetime(lifetime time.Duration) Rules {
	r.lifetime = &lifetime
	return r
}

// WithClaim is the rules, and that the claim name is as pattern says.
func (r Rules) WithClaim(name, pattern string) Rules {
	claims := maps.Clone(r.claims)
	if claims == nil {
		claims = map[string]string{}
	}
	claims[name] = pattern
	r.claims = claims
	return r
}

// presented is token held to rules at the instant clock tells, as the
// engine is handed it: the token, and what it is held to that was issued
// with it, each added to secrets and named by its place.
func presented(token secret.Secret, rules Rules, clock func() time.Time, secrets *[]secret.Secret) map[string]any {
	request := map[string]any{
		"token":     lend.Place(token, secrets),
		"issuers":   append([]string{}, rules.Issuers...),
		"audiences": append([]string{}, rules.Audiences...),
		"now":       told(clock),
	}
	if rules.Profile != "" {
		request["profile"] = rules.Profile
	}
	if rules.party != nil {
		request["party"] = *rules.party
	}
	if rules.nonce != nil {
		request["nonce"] = lend.Place(secret.New(*rules.nonce), secrets)
	}
	if rules.accessToken != nil {
		request["access_token"] = lend.Place(*rules.accessToken, secrets)
	}
	if rules.code != nil {
		request["code"] = lend.Place(*rules.code, secrets)
	}
	if rules.RequireHashes {
		request["require_hashes"] = true
	}
	if rules.Algorithms != nil {
		request["algorithms"] = rules.Algorithms
	}
	for name, value := range map[string]*time.Duration{"leeway": rules.Leeway, "max_age": rules.maxAge, "lifetime": rules.lifetime} {
		if value != nil {
			request[name] = int64(*value / time.Second)
		}
	}
	if rules.FewestRSABits != nil {
		request["fewest_rsa_bits"] = *rules.FewestRSABits
	}
	if rules.claims != nil {
		request["claims"] = rules.claims
	}
	return request
}

// A package of the module that takes a token, such as webhook, lends its
// handle to the engine's calls through this, and takes the token one of
// its own calls answers.
func init() {
	native.IDToken = func(given any) *native.Handle {
		if token, ok := given.(*IDToken); ok && token != nil {
			return token.handle
		}
		return nil
	}
	native.TakeIDToken = func(f *native.Frame) (any, error) { return taken(f) }
}

// IDToken is a token that was checked. What it says is asked for, and is
// not shown: it is printed as its issuer alone.
type IDToken struct {
	handle  *native.Handle
	issuer  string
	subject *string
	id      string
	until   time.Time
}

// sayings is what a token says, as the engine writes it.
type sayings struct {
	Issuer  string  `json:"issuer"`
	Subject *string `json:"subject"`
}

// taken is the token the call that wrote OutHandle answers, with what it
// says, its id and until when it is taken.
func taken(f *native.Frame) (*IDToken, error) {
	handle := f.Handed("lunarlight_id_token_free")
	said, err := native.JSONOf[sayings](f, "lunarlight_id_token_said", f.Handle(handle))
	token := &IDToken{handle: handle, issuer: said.Issuer, subject: said.Subject}
	if err == nil {
		token.id, err = f.TextOf("lunarlight_id_token_id", f.Handle(handle))
	}
	var until string
	if err == nil {
		until, err = f.TextOf("lunarlight_id_token_until", f.Handle(handle))
	}
	if err == nil {
		token.until, err = native.Instant(until)
	}
	return token, err
}

// Issuer is who issued it.
func (t *IDToken) Issuer() string { return t.issuer }

// Subject is whom it is about, and false where a bearer token names none.
func (t *IDToken) Subject() (string, bool) {
	if t.subject == nil {
		return "", false
	}
	return *t.subject, true
}

// ID is which token it is: `openid:` and the SHA-256 of its first two
// parts and the dot between them, as they were presented, in lower-case
// hex. A caller that takes each token once keeps it by this.
func (t *IDToken) ID() string { return t.id }

// Until is until when it is accepted: its expiry and the leeway it was
// checked with, and the last instant there is where that is past it. A
// caller that takes each token once keeps its ID until then.
func (t *IDToken) Until() time.Time { return t.until }

// String names the token by its issuer.
func (t *IDToken) String() string { return "IDToken(issuer=" + t.issuer + ")" }

// Close frees the token now, rather than when it is no longer reached.
func (t *IDToken) Close() { t.handle.Close() }

// Claim is its claim name as text, where it carries one a pattern reads.
func (t *IDToken) Claim(ctx context.Context, name string) (string, bool, error) {
	type claimed struct {
		text  string
		found bool
	}
	found, err := native.Run(ctx, component, func(f *native.Frame) (claimed, error) {
		text, ok, err := f.OptionalOf("lunarlight_id_token_claim", f.Handle(t.handle), f.Text(name))
		return claimed{text: text, found: ok}, err
	})
	return found.text, found.found, refused(err)
}

// keys is an issuer's keys as JSON, to be written into a request as they
// are.
func keys(jwks []byte) any {
	return json.RawMessage(jwks)
}

// Check is the token token, checked with the issuer's keys jwks, as it
// publishes them, against rules, at the instant clock tells: the host's
// clock, where it is nil. It refuses one that is not accepted with a
// [*RefusedError], and keys that are nil as [UnusableKey].
func Check(ctx context.Context, token secret.Secret, jwks []byte, rules Rules, clock func() time.Time) (*IDToken, error) {
	var secrets []secret.Secret
	request := presented(token, rules, clock, &secrets)
	if jwks != nil {
		request["jwks"] = keys(jwks)
	}
	checked, err := native.Run(ctx, component, func(f *native.Frame) (*IDToken, error) {
		if _, err := f.Call("lunarlight_openid_check", f.JSON(request), lend.Secrets(f, secrets), f.OutHandle()); err != nil {
			return nil, err
		}
		return taken(f)
	})
	if err != nil {
		return nil, refused(err)
	}
	return checked, nil
}

// Screened is a token the screen passed: its Issuer, and the KeyID it
// names, empty where it names none. Nothing is proven until it is checked
// whole.
type Screened struct {
	Issuer string
	KeyID  string
}

// Screen is the token token held to rules with no key, at the instant
// clock tells, as [Check] holds it, for a caller that fetches the issuer's
// keys for each token: the issuer and the key it names. Nothing is proven:
// a token the screen passes is checked whole, its signature first. It
// refuses one that is not accepted with a [*RefusedError].
func Screen(ctx context.Context, token secret.Secret, rules Rules, clock func() time.Time) (Screened, error) {
	var secrets []secret.Secret
	request := presented(token, rules, clock, &secrets)
	type screened struct {
		Issuer string  `json:"issuer"`
		KeyID  *string `json:"key_id"`
	}
	said, err := native.Run(ctx, component, func(f *native.Frame) (screened, error) {
		return native.JSONOf[screened](f, "lunarlight_openid_screen", f.JSON(request), lend.Secrets(f, secrets))
	})
	passed := Screened{Issuer: said.Issuer}
	if said.KeyID != nil {
		passed.KeyID = *said.KeyID
	}
	return passed, refused(err)
}

// IsAlgorithm answers whether name names an algorithm a token is checked
// with, as JWS names it.
func IsAlgorithm(ctx context.Context, name string) (bool, error) {
	is, err := native.Run(ctx, component, func(f *native.Frame) (bool, error) {
		return f.BoolOf("lunarlight_openid_is_algorithm", f.Text(name))
	})
	return is, refused(err)
}
