package webhook

import (
	"context"
	"encoding/json"
	"slices"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/openid"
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

// FromIDToken is what token proved, which [Verified.Once] accepts once: a
// delivery under the scheme `openid`, presented rather than signed, whose
// id is the token's [openid.IDToken.ID] and whose signed time is accepted
// until its [openid.IDToken.Until]. It names no key and no digest, as a
// token covers no body. A token is presented again and again until it
// expires, so a caller that takes each once refuses it a second time.
func FromIDToken(ctx context.Context, token *openid.IDToken) (*Verified, error) {
	made, err := native.Run(ctx, component, func(f *native.Frame) (*Verified, error) {
		if _, err := f.Call("lunarlight_id_token_verified", f.Handle(native.IDToken(token)), f.OutHandle()); err != nil {
			return nil, err
		}
		return verified(f)
	})
	return made, refused(err, nil)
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
// a [*RefusedError]. The token is checked under the rules of the openid
// package, and [FromIDToken] makes what it proved a delivery.
func CheckBotFramework(ctx context.Context, activity Activity) (*openid.IDToken, error) {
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
	token, err := native.Run(ctx, component, func(f *native.Frame) (*openid.IDToken, error) {
		if _, err := f.Call("lunarlight_webhook_check_bot_framework", f.JSON(request), lend.Secrets(f, secrets), f.OutHandle()); err != nil {
			return nil, err
		}
		made, err := native.TakeIDToken(f)
		// openid's hook answers its own token, or an error.
		token, _ := made.(*openid.IDToken)
		return token, err
	})
	if err != nil {
		return nil, refused(err, nil)
	}
	return token, nil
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
// channels alone: a token that names one, as [openid.Screen] reads its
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
