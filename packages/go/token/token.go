package token

import (
	"context"
	"errors"
	"strconv"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// component is the name the engine carries this package's engine by.
const component = "token"

// Error is what the engine refuses, by its kind: of a token read,
// `malformed`, `unknown_key`, `bad_signature`, `wrong_purpose`, `expired`
// and the like; of what is asked, `weak_key`, `bad_lasts`, `bad_digits`,
// `bad_secret` and the like.
type Error struct {
	said *lunarlight.Error
}

// Kind is why the engine refused, in every language.
func (e *Error) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *Error) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *Error) Unwrap() error { return e.said }

// raised is a refusal of the engine's as an [*Error]; a request that could
// not be read, or a fault, as every package answers one.
func raised(err error) error {
	var said *lunarlight.Error
	if !errors.As(err, &said) {
		return err
	}
	switch said.Kind() {
	case lunarlight.Request, lunarlight.Unanswered, lunarlight.Fault:
		return err
	default:
		return &Error{said: said}
	}
}

// place is a secret the engine names by its place among those it hands
// over.
type place struct {
	Secret int `json:"secret"`
}

// among is the one of handed, the secrets the engine handed over, that p
// names, or a fault where it names none of them.
func (p place) among(handed []string) (string, error) {
	return native.At(handed, p.Secret)
}

// at is the instant of seconds since the Unix epoch, in UTC.
func at(seconds int64) time.Time {
	return time.Unix(seconds, 0).UTC()
}

// made is the JSON the engine's function name answers request with, read
// into v, and the secret it names at where among those it hands over: the
// call is handed random bytes, and lent secrets, which request names.
func made(ctx context.Context, name string, request map[string]any, random []byte, secrets []secret.Secret, v any, where func() place) (secret.Secret, error) {
	value, err := native.Run(ctx, component, func(f *native.Frame) (string, error) {
		named := func(handed []string) (string, error) { return where().among(handed) }
		return lend.Drawn(f, name, v, named, f.JSON(request), f.Bytes(random), lend.Secrets(f, secrets))
	})
	return secret.New(value), raised(err)
}

// asked is the JSON the engine's function name answers request with, each
// of secrets lent by its place, read into v.
func asked(ctx context.Context, name string, request map[string]any, secrets []secret.Secret, v any) error {
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		if _, err := f.Call(name, f.JSON(request), lend.Secrets(f, secrets), f.OutBuffer()); err != nil {
			return struct{}{}, err
		}
		return struct{}{}, f.TakeJSON(v)
	})
	return raised(err)
}

// Key is a key by its id: its JWK, or of an Ed25519 private key that signs,
// its PEM.
type Key struct {
	id    string
	value secret.Secret
	pem   bool
}

// JWK is the key id whose JWK is jwk: a shared key, a private key, or a
// public key that reads what its private half signed.
func JWK(id string, jwk secret.Secret) Key {
	return Key{id: id, value: jwk}
}

// PEM is the Ed25519 private key id whose PKCS#8 PEM is pem, which signs.
func PEM(id string, pem secret.Secret) Key {
	return Key{id: id, value: pem, pem: true}
}

// ID is the key's id.
func (k Key) ID() string { return k.id }

// lent is the key as a request names it, its secret lent among secrets.
func (k Key) lent(secrets *[]secret.Secret) map[string]any {
	named := "jwk"
	if k.pem {
		named = "pem"
	}
	return map[string]any{"id": k.id, named: place{Secret: lend.Place(k.value, secrets)}}
}

// Mint is a token to mint: its purpose, the seconds it lasts, and the
// subject, the issuer and the audience it names, nil where it names none.
type Mint struct {
	Purpose  string
	Lasts    uint64
	Subject  *string
	Issuer   *string
	Audience *string
}

// Minted is a token minted: the token handed to its holder, the hash it is
// kept by, and when it was issued and expires.
type Minted struct {
	Token   secret.Secret
	Hash    string
	Issued  time.Time
	Expires time.Time
}

// optional sets each of named that is given in request.
func optional(request map[string]any, named map[string]*string) {
	for name, given := range named {
		if given != nil {
			request[name] = *given
		}
	}
}

// MintToken is the token asked signed under signing at now, its id drawn
// from random.
func MintToken(ctx context.Context, signing Key, asked Mint, now time.Time, random []byte) (Minted, error) {
	var secrets []secret.Secret
	request := map[string]any{
		"signing": signing.lent(&secrets), "purpose": asked.Purpose, "lasts": asked.Lasts, "now": now.UnixMilli(),
	}
	optional(request, map[string]*string{"subject": asked.Subject, "issuer": asked.Issuer, "audience": asked.Audience})
	var read struct {
		Token   place  `json:"token"`
		Hash    string `json:"hash"`
		Issued  int64  `json:"issued"`
		Expires int64  `json:"expires"`
	}
	token, err := made(ctx, "lunarlight_token_mint", request, random, secrets, &read, func() place { return read.Token })
	if err != nil {
		return Minted{}, err
	}
	return Minted{Token: token, Hash: read.Hash, Issued: at(read.Issued), Expires: at(read.Expires)}, nil
}

// Expect is what a token read is held to: its purpose, the seconds of
// leeway its times are read with, the engine's where nil, the issuer and
// the audience it names, nil where none is asked, and, where a store says
// whether the token was taken, Written: a token is taken once, and refused
// as `already_used` the next time.
type Expect struct {
	Purpose  string
	Leeway   *uint64
	Issuer   *string
	Audience *string
	Written  *bool
}

// Claims is what a token read says: the key it was signed with, its
// purpose, when it was issued and expires, its subject and its issuer, nil
// where it names none, the hash it is kept by, and Until, when a store may
// forget it was taken.
type Claims struct {
	KeyID   string
	Purpose string
	Issued  time.Time
	Expires time.Time
	Subject *string
	Issuer  *string
	Hash    string
	Until   time.Time
}

// claimsRead is the claims as the engine writes them, each instant in
// seconds since the Unix epoch.
type claimsRead struct {
	KeyID   string  `json:"key_id"`
	Purpose string  `json:"purpose"`
	Issued  int64   `json:"issued"`
	Expires int64   `json:"expires"`
	Subject *string `json:"subject"`
	Issuer  *string `json:"issuer"`
	Hash    string  `json:"hash"`
	Until   int64   `json:"until"`
}

// Read is the claims of token, held to keys and expect at now.
func Read(ctx context.Context, token secret.Secret, keys []Key, expect Expect, now time.Time) (Claims, error) {
	var secrets []secret.Secret
	ring := make([]map[string]any, 0, len(keys))
	for _, key := range keys {
		ring = append(ring, key.lent(&secrets))
	}
	request := map[string]any{"keys": ring, "purpose": expect.Purpose, "now": now.UnixMilli()}
	request["token"] = place{Secret: lend.Place(token, &secrets)}
	if expect.Leeway != nil {
		request["leeway"] = *expect.Leeway
	}
	if expect.Written != nil {
		request["written"] = *expect.Written
	}
	optional(request, map[string]*string{"issuer": expect.Issuer, "audience": expect.Audience})
	var read claimsRead
	if err := asked(ctx, "lunarlight_token_read", request, secrets, &read); err != nil {
		return Claims{}, err
	}
	return Claims{
		KeyID: read.KeyID, Purpose: read.Purpose, Issued: at(read.Issued), Expires: at(read.Expires),
		Subject: read.Subject, Issuer: read.Issuer, Hash: read.Hash, Until: at(read.Until),
	}, nil
}

// Drawn is a token of random bytes alone, and the hash it is kept by.
type Drawn struct {
	Token secret.Secret
	Hash  string
}

// Random is a token of 32 of random alone, and its hash. It refuses fewer
// with an [*Error] of kind `unrandom`.
func Random(ctx context.Context, random []byte) (Drawn, error) {
	var read struct {
		Token place  `json:"token"`
		Hash  string `json:"hash"`
	}
	value, err := native.Run(ctx, component, func(f *native.Frame) (string, error) {
		named := func(handed []string) (string, error) { return read.Token.among(handed) }
		return lend.Drawn(f, "lunarlight_token_random", &read, named, f.Bytes(random))
	})
	if err != nil {
		return Drawn{}, raised(err)
	}
	return Drawn{Token: secret.New(value), Hash: read.Hash}, nil
}

// HashOf is the hash token is kept by.
func HashOf(ctx context.Context, token secret.Secret) (string, error) {
	var secrets []secret.Secret
	request := map[string]any{"token": place{Secret: lend.Place(token, &secrets)}}
	var hash string
	err := asked(ctx, "lunarlight_token_hash", request, secrets, &hash)
	return hash, err
}

// HashHolds is whether token is the one the hash written is of. It refuses
// a hash that is not written as one with an [*Error] of kind `bad_hash`.
func HashHolds(ctx context.Context, token secret.Secret, written string) (bool, error) {
	var secrets []secret.Secret
	request := map[string]any{"token": place{Secret: lend.Place(token, &secrets)}, "written": written}
	var holds bool
	err := asked(ctx, "lunarlight_token_hash", request, secrets, &holds)
	return holds, err
}

// HashHexHolds is whether token is the one of the kept hash whose digits
// alone are hex, for a store that keeps them without what [HashOf] writes
// before them. It refuses what is not 64 lowercase hex digits with an
// [*Error] of kind `bad_hash`.
func HashHexHolds(ctx context.Context, token secret.Secret, hex string) (bool, error) {
	var secrets []secret.Secret
	request := map[string]any{"token": place{Secret: lend.Place(token, &secrets)}, "hex": hex}
	var holds bool
	err := asked(ctx, "lunarlight_token_hash", request, secrets, &holds)
	return holds, err
}

// Codes is one-time codes kept under a key, of a number of digits or the
// engine's: each is kept by an HMAC of its purpose, its subject and
// itself, so a kept code tells nothing of the code.
type Codes struct {
	key    secret.Secret
	digits int
}

// NewCodes is the codes kept under key, of digits digits, the engine's
// where it is 0.
func NewCodes(key secret.Secret, digits int) Codes {
	return Codes{key: key, digits: digits}
}

// String is the codes as they print: their digits, never their key.
func (c Codes) String() string {
	return "Codes(digits=" + strconv.Itoa(c.digits) + ")"
}

// request is a request about the codes, their key lent among secrets.
func (c Codes) request(purpose, subject string, secrets *[]secret.Secret) map[string]any {
	request := map[string]any{"key": place{Secret: lend.Place(c.key, secrets)}, "purpose": purpose, "subject": subject}
	if c.digits != 0 {
		request["digits"] = c.digits
	}
	return request
}

// MintedCode is a one-time code minted: the code sent to its holder, and
// the kept form it is held to.
type MintedCode struct {
	Code secret.Secret
	Kept string
}

// Mint is a code for purpose and subject, drawn from random.
func (c Codes) Mint(ctx context.Context, purpose, subject string, random []byte) (MintedCode, error) {
	var secrets []secret.Secret
	request := c.request(purpose, subject, &secrets)
	var read struct {
		Code place  `json:"code"`
		Kept string `json:"kept"`
	}
	code, err := made(ctx, "lunarlight_token_code_mint", request, random, secrets, &read, func() place { return read.Code })
	if err != nil {
		return MintedCode{}, err
	}
	return MintedCode{Code: code, Kept: read.Kept}, nil
}

// Kept is the kept form of code for purpose and subject.
func (c Codes) Kept(ctx context.Context, purpose, subject string, code secret.Secret) (string, error) {
	var secrets []secret.Secret
	request := c.request(purpose, subject, &secrets)
	request["code"] = place{Secret: lend.Place(code, &secrets)}
	var kept string
	err := asked(ctx, "lunarlight_token_code_kept", request, secrets, &kept)
	return kept, err
}

// Holds is whether presented is the code kept for purpose and subject.
func (c Codes) Holds(ctx context.Context, kept, purpose, subject string, presented secret.Secret) (bool, error) {
	var secrets []secret.Secret
	request := c.request(purpose, subject, &secrets)
	request["kept"] = kept
	request["presented"] = place{Secret: lend.Place(presented, &secrets)}
	var holds bool
	err := asked(ctx, "lunarlight_token_code_holds", request, secrets, &holds)
	return holds, err
}
