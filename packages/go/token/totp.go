package token

import (
	"context"
	"strconv"
	"strings"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// MostSubjectBytes is the most bytes of UTF-8 a subject, or an issuer or
// an account an otpauth:// address names, is written in.
const MostSubjectBytes = 128

// TotpStep is the seconds of a TOTP step.
const TotpStep = 30

// TotpDigits is the digits of a TOTP code where none are asked for.
const TotpDigits = 6

// Totp is a secret shared with an authenticator app, and the digits of its
// codes.
//
// The secret never prints, and leaves only through [Totp.Base32] and
// [Totp.URI], where the application shows it once. A code carries no count
// and no record of its use: [Totp.Check] answers the step a code holds at,
// and the caller keeps the last step it took and hands it back, so a code
// is taken once.
type Totp struct {
	secret secret.Secret
	digits int
}

// FromBase32 is the secret text writes in base32, as an app's setup shows
// it or a person types it: letters in either case, spaces anywhere, and
// `=` only at its end. It refuses with an [*Error] of kind `bad_secret`
// what is no base32 of a secret of 16 to 64 bytes.
func FromBase32(ctx context.Context, text string) (Totp, error) {
	if _, err := (Totp{secret: secret.New(text)}).Code(ctx, 0); err != nil {
		return Totp{}, err
	}
	// What the engine read is whole bytes, so the text written as base32
	// writes it is the same secret, and works out the same codes.
	written := strings.ToUpper(strings.TrimRight(strings.ReplaceAll(text, " ", ""), "="))
	return Totp{secret: secret.New(written)}, nil
}

// Digits is the same secret, its codes of digits digits. It refuses with
// an [*Error] of kind `bad_digits` a number outside 6 to 8.
func (t Totp) Digits(ctx context.Context, digits int) (Totp, error) {
	asked := Totp{secret: t.secret, digits: digits}
	if _, err := asked.Code(ctx, 0); err != nil {
		return Totp{}, err
	}
	return asked, nil
}

// Length is how many digits a code has.
func (t Totp) Length() int {
	if t.digits == 0 {
		return TotpDigits
	}
	return t.digits
}

// String is the secret as it prints: its digits, never the secret.
func (t Totp) String() string {
	return "Totp(digits=" + strconv.Itoa(t.Length()) + ")"
}

// Base32 is the secret in base32, upper case and without padding.
func (t Totp) Base32() secret.Secret {
	return t.secret
}

// labelled is name, an issuer or an account, as an otpauth:// address
// holds it: every byte but the unreserved ones of RFC 3986 percent-encoded.
func labelled(name string) (string, error) {
	if name == "" || len(name) > MostSubjectBytes || strings.Contains(name, ":") {
		return "", &Error{refusal: native.Refused(lunarlight.NewError("bad_label", "an issuer or account is empty, too long, or holds a `:`", nil))}
	}
	const hex = "0123456789ABCDEF"
	var written strings.Builder
	for _, one := range []byte(name) {
		switch {
		case 'A' <= one && one <= 'Z', 'a' <= one && one <= 'z', '0' <= one && one <= '9',
			one == '-', one == '.', one == '_', one == '~':
			written.WriteByte(one)
		default:
			written.WriteByte('%')
			written.WriteByte(hex[one>>4])
			written.WriteByte(hex[one&0x0f])
		}
	}
	return written.String(), nil
}

// URI is the otpauth:// address an authenticator app reads the secret
// from: the issuer and the account with a `:` between them, and the
// secret, the issuer again, the algorithm, the digits and the seconds of a
// step as its query. It holds the secret, so it is a [secret.Secret]. It
// refuses with an [*Error] of kind `bad_label` a name that is empty,
// longer than [MostSubjectBytes], or holds a `:`.
func (t Totp) URI(issuer, account string) (secret.Secret, error) {
	by, err := labelled(issuer)
	if err != nil {
		return secret.Secret{}, err
	}
	whose, err := labelled(account)
	if err != nil {
		return secret.Secret{}, err
	}
	return secret.New("otpauth://totp/" + by + ":" + whose + "?secret=" + t.secret.Expose() + "&issuer=" + by +
		"&algorithm=SHA1&digits=" + strconv.Itoa(t.Length()) + "&period=" + strconv.Itoa(TotpStep)), nil
}

// request is a request about the secret, lent among secrets.
func (t Totp) request(secrets *[]secret.Secret) map[string]any {
	request := map[string]any{"secret": place{Secret: lend.Place(t.secret, secrets)}}
	if t.digits != 0 {
		request["digits"] = t.digits
	}
	return request
}

// Code is the code of step, written in decimal with its leading zeros. It
// refuses with an [*Error] of kind `bad_step` a step below 0 or past the
// most a step is.
func (t Totp) Code(ctx context.Context, step int64) (secret.Secret, error) {
	var secrets []secret.Secret
	request := t.request(&secrets)
	request["step"] = step
	code, err := native.Run(ctx, component, func(f *native.Frame) (string, error) {
		if _, err := f.Call("lunarlight_token_totp_code", f.JSON(request), lend.Secrets(f, secrets), f.OutHandle()); err != nil {
			return "", err
		}
		return lend.One(f)
	})
	if err != nil {
		return secret.Secret{}, raised(err)
	}
	return secret.New(code), nil
}

// Check is the step presented holds at, at now: the latest of the step now
// and the one either side whose code it is, past after, the last step
// taken, where after is not nil; and false where it holds at none. What is
// not as many digits as a code is holds nothing. It refuses with an
// [*Error] of kind `bad_step` an after below 0 or past the most a step is,
// before any code is worked out.
func (t Totp) Check(ctx context.Context, now time.Time, presented string, after *int64) (int64, bool, error) {
	var secrets []secret.Secret
	request := t.request(&secrets)
	request["now"] = now.UnixMilli()
	request["presented"] = place{Secret: lend.Place(secret.New(presented), &secrets)}
	if after != nil {
		request["after"] = *after
	}
	var held *int64
	if err := asked(ctx, "lunarlight_token_totp_check", request, secrets, &held); err != nil {
		return 0, false, err
	}
	if held == nil {
		return 0, false, nil
	}
	return *held, true, nil
}
