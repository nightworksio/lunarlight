package token_test

import (
	"context"
	"encoding/hex"
	"errors"
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/token"
)

// Every vector of vectors/token/, answered through this package as the
// bridge's own runner answers it: every key, token and code a secret, lent
// as the library's handle, and every instant a time.Time.
//
// A step a vector writes as text, a fraction or null is no int64, which
// Go's types refuse before the engine is asked: such a case is answered as
// the refusal it expects, `bad_step`, and every other step is handed over.

// text is what given holds under name, as a text.
func text(given map[string]any, name string) string {
	held, _ := vectors.Text(given[name])
	return held
}

// optional is what given holds under name, as a text, or nil where it
// holds none.
func optional(given map[string]any, name string) *string {
	held, ok := vectors.Text(given[name])
	if !ok {
		return nil
	}
	return &held
}

// moment is the instant a vector writes in RFC 3339.
func moment(given map[string]any) (time.Time, error) {
	return time.Parse(time.RFC3339Nano, text(given, "now"))
}

// shown is an instant as a vector writes it: to the second, in UTC.
func shown(at time.Time) string {
	return at.UTC().Format("2006-01-02T15:04:05Z")
}

// key is a key `{ "id", "jwk" }` with its JWK a secret.
func key(entry any) (token.Key, error) {
	held := vectors.Object(entry)
	jwk, err := vectors.Marshal(held["jwk"])
	return token.JWK(text(held, "id"), secret.New(string(jwk))), err
}

// codes is the codes the case names: their key a secret, and their digits.
func codes(given map[string]any) (token.Codes, error) {
	written, err := vectors.Marshal(given["key"])
	digits, _ := vectors.Int(given["digits"])
	return token.NewCodes(secret.New(string(written)), int(digits)), err
}

// totp is the TOTP secret the case names, of the digits it names.
func totp(given map[string]any) (token.Totp, error) {
	read, err := token.FromBase32(context.Background(), text(given, "secret"))
	if err != nil {
		return token.Totp{}, err
	}
	if digits, ok := vectors.Int(given["digits"]); ok {
		return read.Digits(context.Background(), int(digits))
	}
	return read, nil
}

// errStep is a step Go's types do not hold.
var errStep = errors.New("no step an int64 holds")

// step is the step given holds under name, nil where it holds none.
func step(given map[string]any, name string) (*int64, error) {
	held, there := given[name]
	if !there {
		return nil, nil
	}
	number, ok := vectors.Int(held)
	if !ok {
		return nil, errStep
	}
	return &number, nil
}

// minted is a case of mint/ answered.
func minted(given map[string]any) (any, error) {
	signing, err := key(given["signing"])
	if err != nil {
		return nil, err
	}
	now, err := moment(given)
	if err != nil {
		return nil, err
	}
	nonce, err := hex.DecodeString(text(given, "nonce"))
	if err != nil {
		return nil, err
	}
	lasts, _ := vectors.Int(given["lasts"])
	asked := token.Mint{
		Purpose: text(given, "purpose"), Lasts: uint64(lasts),
		Subject: optional(given, "subject"), Issuer: optional(given, "issuer"), Audience: optional(given, "audience"),
	}
	made, err := token.MintToken(context.Background(), signing, asked, now, nonce)
	return map[string]any{
		"token": made.Token.Expose(), "hash": made.Hash, "issued": shown(made.Issued), "expires": shown(made.Expires),
	}, err
}

// read is a case of read/ or once/ answered.
func read(given map[string]any) (any, error) {
	listed, _ := given["keys"].([]any)
	keys := make([]token.Key, 0, len(listed))
	for _, entry := range listed {
		held, err := key(entry)
		if err != nil {
			return nil, err
		}
		keys = append(keys, held)
	}
	now, err := moment(given)
	if err != nil {
		return nil, err
	}
	expect := token.Expect{Purpose: text(given, "purpose"), Issuer: optional(given, "issuer"), Audience: optional(given, "audience")}
	if leeway, ok := vectors.Int(given["leeway"]); ok {
		seconds := uint64(leeway)
		expect.Leeway = &seconds
	}
	if written, ok := given["written"].(bool); ok {
		expect.Written = &written
	}
	claims, err := token.Read(context.Background(), secret.New(text(given, "token")), keys, expect, now)
	return map[string]any{
		"key_id": claims.KeyID, "purpose": claims.Purpose, "issued": shown(claims.Issued), "expires": shown(claims.Expires),
		"subject": claims.Subject, "issuer": claims.Issuer, "hash": claims.Hash, "until": shown(claims.Until),
	}, err
}

// coded is a case of code/ answered.
func coded(name string, given map[string]any) (any, error) {
	held, err := codes(given)
	if err != nil {
		return nil, err
	}
	purpose, subject := text(given, "purpose"), text(given, "subject")
	if !strings.HasPrefix(name, "code/mint/") {
		return held.Holds(context.Background(), text(given, "kept"), purpose, subject, secret.New(text(given, "presented")))
	}
	drawn, err := hex.DecodeString(text(given, "drawn"))
	if err != nil {
		return nil, err
	}
	code, err := held.Mint(context.Background(), purpose, subject, drawn)
	if err != nil {
		return nil, err
	}
	// The code minted is kept as the keeping of it writes it.
	if kept, err := held.Kept(context.Background(), purpose, subject, code.Code); err != nil || kept != code.Kept {
		return nil, fmt.Errorf("the code minted is kept as %q, not %q: %v", kept, code.Kept, err)
	}
	return map[string]any{"code": code.Code.Expose(), "kept": code.Kept}, nil
}

// checked is a case of totp/check/ answered: the step the code holds at,
// or null.
func checked(held token.Totp, given map[string]any) (any, error) {
	after, err := step(given, "after")
	if err != nil {
		return nil, err
	}
	now, err := moment(given)
	if err != nil {
		return nil, err
	}
	at, holds, err := held.Check(context.Background(), now, text(given, "presented"), after)
	if err != nil || !holds {
		return nil, err
	}
	return at, nil
}

// totped is a case of totp/ answered.
func totped(name string, given map[string]any) (any, error) {
	held, err := totp(given)
	if err != nil {
		return nil, err
	}
	switch {
	case strings.HasPrefix(name, "totp/uri/"):
		uri, err := held.URI(text(given, "issuer"), text(given, "account"))
		return uri.Expose(), err
	case strings.HasPrefix(name, "totp/check/"):
		return checked(held, given)
	case strings.HasPrefix(name, "totp/base32/"):
		// A secret as it is written works out the same code as the
		// spelling that was read.
		again, err := token.FromBase32(context.Background(), held.Base32().Expose())
		if err != nil {
			return nil, err
		}
		first, _ := held.Code(context.Background(), 0)
		second, _ := again.Code(context.Background(), 0)
		if first.Expose() != second.Expose() {
			return nil, errors.New("a secret written again works out another code")
		}
		return held.Base32().Expose(), nil
	}
	asked, err := step(given, "step")
	if err != nil {
		return nil, err
	}
	var at int64
	if asked != nil {
		at = *asked
	}
	code, err := held.Code(context.Background(), at)
	return code.Expose(), err
}

// answer is the answer this package gives given, in the shape of its
// expect.
func answer(name string, given map[string]any) (any, error) {
	switch kind := strings.Split(name, "/")[0]; kind {
	case "mint":
		return minted(given)
	case "read", "once":
		return read(given)
	case "hash":
		held := secret.New(text(given, "token"))
		if strings.HasPrefix(name, "hash/read/") {
			return token.HashHolds(context.Background(), held, text(given, "written"))
		}
		if strings.HasPrefix(name, "hash/hex/") {
			return token.HashHexHolds(context.Background(), held, text(given, "hex"))
		}
		return token.HashOf(context.Background(), held)
	case "random":
		drawn, err := hex.DecodeString(text(given, "drawn"))
		if err != nil {
			return nil, err
		}
		made, err := token.Random(context.Background(), drawn)
		return map[string]any{"token": made.Token.Expose(), "hash": made.Hash}, err
	case "code":
		return coded(name, given)
	case "totp":
		return totped(name, given)
	default:
		return nil, fmt.Errorf("%s is no kind of case of token", kind)
	}
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	vectors.AnswerEvery(t, vectors.Read(t, "token"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "token", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(one.Name, given)
		if errors.Is(err, errStep) {
			return expected, map[string]any{"error": "bad_step"}, nil
		}
		var refused *token.Error
		if errors.As(err, &refused) {
			return expected, map[string]any{"error": refused.Kind()}, nil
		}
		return expected, map[string]any{"ok": answered}, err
	})
}
