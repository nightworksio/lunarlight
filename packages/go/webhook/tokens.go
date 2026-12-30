package webhook

import (
	"context"
	"encoding/json"
	"maps"
	"slices"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// keys is an issuer's keys as JSON, to be written into a request as they
// are: nil where there are none.
func keys(jwks []byte) any {
	if jwks == nil {
		return nil
	}
	return json.RawMessage(jwks)
}

// PushedToken is a token pushed to the caller, in the Authorization
// header among Headers, to be checked with the issuer's keys JWKS, as it
// publishes them, for Audience and the account Email, at the instant Clock
// tells: the host's clock, where it is nil. Issuers are the names the
// issuer calls itself by, Google's where they are nil.
type PushedToken struct {
	Headers  []Header
	JWKS     []byte
	Audience string
	Email    string
	Clock    func() time.Time
	Issuers  []string
}

// VerifyToken is the token, checked. It refuses one that is not accepted
// with a [*RefusedError].
func VerifyToken(ctx context.Context, token PushedToken) (*Verified, error) {
	var secrets []secret.Secret
	request := map[string]any{
		"headers":  written(token.Headers, &secrets),
		"jwks":     keys(token.JWKS),
		"audience": token.Audience,
		"email":    token.Email,
		"now":      told(token.Clock),
	}
	if token.Issuers != nil {
		request["issuers"] = token.Issuers
	}
	made, err := native.Run(ctx, component, func(f *native.Frame) (*Verified, error) {
		if _, err := f.Call("lunarlight_webhook_verify_token", f.JSON(request), lend.Secrets(f, secrets), f.OutHandle()); err != nil {
			return nil, err
		}
		return verified(f)
	})
	if err != nil {
		return nil, refused(err, nil)
	}
	return made, nil
}

// CheckJWKS checks an issuer's keys where they are read, before they are
// used. It refuses keys that cannot be used with a [*RefusedError].
func CheckJWKS(ctx context.Context, jwks []byte) error {
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		_, err := f.Call("lunarlight_webhook_check_jwks", f.Bytes(jwks))
		return struct{}{}, err
	})
	return refused(err, nil)
}

// IsTokenAlgorithm answers whether name names an algorithm an ID token is
// checked with, as JWS names it.
func IsTokenAlgorithm(ctx context.Context, name string) (bool, error) {
	is, err := native.Run(ctx, component, func(f *native.Frame) (bool, error) {
		if _, err := f.Call("lunarlight_webhook_is_token_algorithm", f.Text(name), f.OutBool()); err != nil {
			return false, err
		}
		return f.ReadBool()
	})
	return is, refused(err, nil)
}

// IDTokenRules is what an ID token is held to: one of Issuers issued it
// for one of Audiences. Profile is `id_token`, where it is empty, or `jwt`
// for a bearer token that need not name `sub` or `iat`; a rule that is
// empty or nil is the engine's own; the durations are counted in whole
// seconds. What narrows the tokens that are accepted is stated by a method,
// which takes a value: a nil or an empty field would leave out a rule that
// was meant, and nobody would hear of it. The rules name no time: a check
// reads it from its clock, so one set of rules holds every token.
type IDTokenRules struct {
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
func (r IDTokenRules) WithParty(party string) IDTokenRules {
	r.party = &party
	return r
}

// WithNonce is the rules, and that the token answers the sign-in that was
// asked for with nonce. An empty one is held to as any other is, so a nonce
// a session has lost refuses every token.
func (r IDTokenRules) WithNonce(nonce string) IDTokenRules {
	r.nonce = &nonce
	return r
}

// WithAccessToken is the rules, and that the token's hash is held to the
// access token issued with it.
func (r IDTokenRules) WithAccessToken(token secret.Secret) IDTokenRules {
	r.accessToken = &token
	return r
}

// WithCode is the rules, and that the token's hash is held to the code
// issued with it.
func (r IDTokenRules) WithCode(code secret.Secret) IDTokenRules {
	r.code = &code
	return r
}

// WithMaxAge is the rules, and that the user signed in no longer than age
// ago.
func (r IDTokenRules) WithMaxAge(age time.Duration) IDTokenRules {
	r.maxAge = &age
	return r
}

// WithLifetime is the rules, and that the token is valid for no longer than
// lifetime.
func (r IDTokenRules) WithLifetime(lifetime time.Duration) IDTokenRules {
	r.lifetime = &lifetime
	return r
}

// WithClaim is the rules, and that the claim name is as pattern says.
func (r IDTokenRules) WithClaim(name, pattern string) IDTokenRules {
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
func presented(token secret.Secret, rules IDTokenRules, clock func() time.Time, secrets *[]secret.Secret) map[string]any {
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

// IDToken is an ID token that was checked. What it says is asked for, and
// is not shown: it is printed as its issuer alone.
type IDToken struct {
	handle  *native.Handle
	issuer  string
	subject *string
}

// idToken is the token the call that wrote OutHandle answers, with what it
// says.
func idToken(f *native.Frame) (*IDToken, error) {
	handle, err := f.TakeHandle("lunarlight_id_token_free")
	if err != nil {
		return nil, err
	}
	if handle == nil {
		return nil, native.Fault("the engine answered no token")
	}
	if _, err := f.Call("lunarlight_id_token_said", f.Handle(handle), f.OutBuffer()); err != nil {
		f.Free(handle)
		return nil, err
	}
	var said struct {
		Issuer  string  `json:"issuer"`
		Subject *string `json:"subject"`
	}
	if err := f.TakeJSON(&said); err != nil {
		f.Free(handle)
		return nil, err
	}
	return &IDToken{handle: handle, issuer: said.Issuer, subject: said.Subject}, nil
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

// String names the token by its issuer.
func (t *IDToken) String() string { return "IDToken(issuer=" + t.issuer + ")" }

// Close frees the token now, rather than when it is no longer reached.
func (t *IDToken) Close() { t.handle.Close() }

// Verified is what was proven, which [Verified.Once] accepts once.
func (t *IDToken) Verified(ctx context.Context) (*Verified, error) {
	made, err := native.Run(ctx, component, func(f *native.Frame) (*Verified, error) {
		if _, err := f.Call("lunarlight_id_token_verified", f.Handle(t.handle), f.OutHandle()); err != nil {
			return nil, err
		}
		return verified(f)
	})
	return made, refused(err, nil)
}

// Claim is its claim name as text, where it carries one a pattern reads.
func (t *IDToken) Claim(ctx context.Context, name string) (string, bool, error) {
	type claimed struct {
		text  string
		found bool
	}
	found, err := native.Run(ctx, component, func(f *native.Frame) (claimed, error) {
		if _, err := f.Call("lunarlight_id_token_claim", f.Handle(t.handle), f.Text(name), f.OutBuffer()); err != nil {
			return claimed{}, err
		}
		text, ok, err := f.TakeOptional()
		return claimed{text: text, found: ok}, err
	})
	return found.text, found.found, refused(err, nil)
}

// checkedBy is the token the call name answers of request, whose
// credentials are secrets.
func checkedBy(ctx context.Context, name string, request map[string]any, secrets []secret.Secret) (*IDToken, error) {
	token, err := native.Run(ctx, component, func(f *native.Frame) (*IDToken, error) {
		if _, err := f.Call(name, f.JSON(request), lend.Secrets(f, secrets), f.OutHandle()); err != nil {
			return nil, err
		}
		return idToken(f)
	})
	if err != nil {
		return nil, refused(err, nil)
	}
	return token, nil
}

// CheckIDToken is the ID token token, checked with the issuer's keys jwks,
// as it publishes them, against rules, at the instant clock tells: the
// host's clock, where it is nil. It refuses one that is not accepted with a
// [*RefusedError].
func CheckIDToken(ctx context.Context, token secret.Secret, jwks []byte, rules IDTokenRules, clock func() time.Time) (*IDToken, error) {
	var secrets []secret.Secret
	request := presented(token, rules, clock, &secrets)
	if jwks != nil {
		request["jwks"] = keys(jwks)
	}
	return checkedBy(ctx, "lunarlight_webhook_check_id_token", request, secrets)
}

// Screened is a token the screen passed: its Issuer, and the KeyID it
// names, empty where it names none. Nothing is proven until it is checked
// whole.
type Screened struct {
	Issuer string
	KeyID  string
}

// ScreenIDToken is the ID token token held to rules with no key, at the
// instant clock tells, as [CheckIDToken] holds it, for a caller that
// fetches the issuer's keys for each token: the issuer and the key it
// names. Nothing is proven: a token the screen passes is checked whole,
// its signature first. It refuses one that is not accepted with a
// [*RefusedError].
func ScreenIDToken(ctx context.Context, token secret.Secret, rules IDTokenRules, clock func() time.Time) (Screened, error) {
	var secrets []secret.Secret
	request := presented(token, rules, clock, &secrets)
	screened, err := native.Run(ctx, component, func(f *native.Frame) (Screened, error) {
		if _, err := f.Call("lunarlight_webhook_screen_id_token", f.JSON(request), lend.Secrets(f, secrets), f.OutBuffer()); err != nil {
			return Screened{}, err
		}
		var said struct {
			Issuer string  `json:"issuer"`
			KeyID  *string `json:"key_id"`
		}
		if err := f.TakeJSON(&said); err != nil {
			return Screened{}, err
		}
		screened := Screened{Issuer: said.Issuer}
		if said.KeyID != nil {
			screened.KeyID = *said.KeyID
		}
		return screened, nil
	})
	return screened, refused(err, nil)
}

// Activity is what a channel posted to a bot through the Bot Framework:
// the Headers it arrived with, whose Authorization header carries the
// token, to be checked with the keys of the framework's set JWKS, as it
// publishes them, for the bot AppID, endorsed for Channel, such as
// `msteams`, under the rules of Cloud: `public`, where it is empty, or
// `us_government`, at the instant Clock tells: the host's clock, where it
// is nil.
type Activity struct {
	Headers []Header
	JWKS    []byte
	AppID   string
	Channel string
	Clock   func() time.Time
	Cloud   string
}

// CheckBotFramework is the token the Bot Framework sent with the activity,
// checked. Its `serviceurl` claim, in lower case as the Bot Connector
// writes it, names the service the activity is answered through, which the
// activity names too, as its `serviceUrl`, and the caller holds the one to
// the other. The token is sent with every activity while it lasts, about
// an hour, so it says nothing of which activity this is: one the Connector
// sends again is told by the activity's own `id`. That refuses no replay, as
// nothing signs the body: whoever has seen the token writes any `id` they
// like for as long as it lasts. It refuses a token that is not accepted with
// a [*RefusedError].
func CheckBotFramework(ctx context.Context, activity Activity) (*IDToken, error) {
	var secrets []secret.Secret
	request := map[string]any{
		"headers": written(activity.Headers, &secrets),
		"jwks":    keys(activity.JWKS),
		"app_id":  activity.AppID,
		"channel": activity.Channel,
		"now":     told(activity.Clock),
	}
	if activity.Cloud != "" {
		request["cloud"] = activity.Cloud
	}
	return checkedBy(ctx, "lunarlight_webhook_check_bot_framework", request, secrets)
}

// Endorsement is the keys of the Bot Framework's set endorsed for a
// channel, by their ids as they were read, nil for one that names none,
// and the ids of the keys it publishes for other channels alone, each once
// and none that an endorsed key names too.
type Endorsement struct {
	Endorsed   []*string
	PassedOver []string
}

// PassesOver answers whether keyID names a key the set publishes for other
// channels alone: a token that names one, as [ScreenIDToken] reads its
// KeyID, is refused as [UnknownKey] for the channel, and is not the sign
// to fetch the set again.
func (e Endorsement) PassesOver(keyID string) bool {
	return slices.Contains(e.PassedOver, keyID)
}

// BotFrameworkEndorsement is the keys of the Bot Framework's set jwks, as
// it publishes them, endorsed for channel, such as `msteams`, which
// [CheckBotFramework] checks a token with, and the ids of those it passes
// over, so a caller tells a token signed by a key the framework does not
// publish from one signed by a key it publishes for another channel. It
// refuses a set that is not one as [UnusableKey], with a [*RefusedError].
func BotFrameworkEndorsement(ctx context.Context, jwks []byte, channel string) (Endorsement, error) {
	endorsement, err := native.Run(ctx, component, func(f *native.Frame) (Endorsement, error) {
		if _, err := f.Call("lunarlight_webhook_bot_framework_endorsement", f.Bytes(jwks), f.Text(channel), f.OutBuffer()); err != nil {
			return Endorsement{}, err
		}
		var said struct {
			Endorsed   []*string `json:"endorsed"`
			PassedOver []string  `json:"passed_over"`
		}
		if err := f.TakeJSON(&said); err != nil {
			return Endorsement{}, err
		}
		return Endorsement{Endorsed: said.Endorsed, PassedOver: said.PassedOver}, nil
	})
	return endorsement, refused(err, nil)
}
