package webhook_test

import (
	"context"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"math"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/webhook"
)

// Every vector of vectors/webhook/, answered through this package as the
// bridge's own runner answers it, and the constants of the crate's
// tables.json.
//
// A delivery is verified as the package is handed one. Where a vector
// lists what was seen, the delivery is accepted once, of a store this test
// keeps. A token whose vector says `screen` is screened first, with no
// keys, and the Bot Framework's key set of an `endorsement` vector is
// sorted by the channel its keys are endorsed for. The vectors under sign/
// are signed and answer their headers, or the kind of the refusal; and
// every delivery a vector accepts as signed is signed again, with each of
// its keys at the time it carries, and verified back to the same answer,
// the two schemes signed with Ed25519 with the key of the first example of
// RFC 8032.

// public is the public half of RFC 8032's first key.
const public = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"

// ed25519 is the schemes signed with Ed25519, whose vectors hold public
// keys.
var ed25519 = []string{"discord", "standard_webhooks_asymmetric"}

// pem is RFC 8032's first key, as PKCS#8 from crypto's fixtures.
func pem(t *testing.T) string {
	t.Helper()
	body, err := os.ReadFile(filepath.Join(vectors.Root(t), "crates/lunarlight-crypto/fixtures/rfc8037-a-pkcs8.b64"))
	if err != nil {
		t.Fatal(err)
	}
	return "-----BEGIN PRIVATE KEY-----\n" + string(body) + "-----END PRIVATE KEY-----\n"
}

// store is a store of the deliveries that were accepted.
type store map[string]bool

// Insert remembers id, and answers whether it is new.
func (s store) Insert(_ context.Context, id string, _ time.Time) (bool, error) {
	if s[id] {
		return false, nil
	}
	s[id] = true
	return true, nil
}

// Release forgets id.
func (s store) Release(_ context.Context, id string) error {
	delete(s, id)
	return nil
}

// text is what given holds under name, as a text.
func text(given map[string]any, name string) string {
	held, _ := given[name].(string)
	return held
}

// moment is the instant a vector writes, in either case of its letters,
// as RFC 3339 allows.
func moment(written any) (time.Time, error) {
	held, _ := written.(string)
	return time.Parse(time.RFC3339Nano, strings.ToUpper(held))
}

// scheme is the scheme a vector writes.
func scheme(given any) (*webhook.Scheme, error) {
	held := vectors.Object(given)
	var made webhook.Scheme
	switch text(held, "kind") {
	case "body":
		made = webhook.BodyScheme(text(held, "header"), text(held, "prefix"), text(held, "hash"), text(held, "encoding"))
	case "stamped":
		made = webhook.StampedScheme(text(held, "header"), text(held, "label"))
	case "token":
		made = webhook.TokenScheme(text(held, "header"))
	default:
		return nil, fmt.Errorf("%v is no scheme", given)
	}
	return &made, nil
}

// headers is the headers a vector writes, as a list of pairs.
func headers(given any) []webhook.Header {
	listed, _ := given.([]any)
	made := make([]webhook.Header, 0, len(listed))
	for _, one := range listed {
		pair, _ := one.([]any)
		if len(pair) == 2 {
			name, _ := pair[0].(string)
			value, _ := pair[1].(string)
			made = append(made, webhook.Header{Name: name, Value: value})
		}
	}
	return made
}

// jwks is the keys a vector writes, as JSON.
func jwks(given any) ([]byte, error) {
	if given == nil {
		return nil, nil
	}
	return vectors.Marshal(given)
}

// key is a key a vector writes.
func key(given any) webhook.Key {
	held := vectors.Object(given)
	value := secret.New(text(held, "secret"))
	if id, ok := held["id"].(string); ok {
		return webhook.NewKeyWithID(value, id)
	}
	return webhook.NewKey(value)
}

// once is the delivery, accepted once where the input lists what was seen.
func once(ctx context.Context, given map[string]any, verified *webhook.Verified, err error) (*webhook.Verified, error) {
	if err != nil {
		return nil, err
	}
	seen, ok := vectors.Texts(given["seen"])
	if _, listed := given["seen"]; !listed || !ok {
		return verified, nil
	}
	held := store{}
	for _, id := range seen {
		held[id] = true
	}
	now, err := moment(given["now"])
	if err != nil {
		return nil, err
	}
	return verified.Once(ctx, held, now)
}

// seconds is whole seconds a vector writes, as a duration.
func seconds(given any) *time.Duration {
	whole, ok := vectors.Int(given)
	if !ok {
		return nil
	}
	held := time.Duration(whole) * time.Second
	return &held
}

// tolerance is the tolerance a vector writes, a number of seconds, as a
// duration holds it: as the longest or the shortest there is where it is
// past them, which the package takes as its bound or as none.
func tolerance(given any) *time.Duration {
	written, ok := number(given)
	if !ok {
		return nil
	}
	held := time.Duration(math.MaxInt64)
	if written < 0 {
		held = time.Duration(math.MinInt64)
	}
	if math.Abs(written) < float64(math.MaxInt64/int64(time.Second)) {
		held = time.Duration(written * float64(time.Second))
	}
	return &held
}

// most is the bound on the signatures a vector writes, a number, as an int
// holds it: its fraction dropped, and as the largest or the smallest int
// where it is past them, which the package takes as its bound or as one.
func most(given any) *int {
	written, ok := number(given)
	if !ok {
		return nil
	}
	held := math.MaxInt
	if written < 0 {
		held = math.MinInt
	}
	if math.Abs(written) < math.MaxInt32 {
		held = int(written)
	}
	return &held
}

// number is the number a vector writes, whole or not, however large.
func number(given any) (float64, bool) {
	written, ok := given.(json.Number)
	if !ok {
		return 0, false
	}
	value, err := written.Float64()
	return value, err == nil
}

// rules is the rules of an ID token a vector writes.
func rules(given map[string]any) (webhook.IDTokenRules, error) {
	issuers, okIssuers := vectors.Texts(given["issuers"])
	audiences, okAudiences := vectors.Texts(given["audiences"])
	if !okIssuers || !okAudiences {
		return webhook.IDTokenRules{}, fmt.Errorf("the issuers and the audiences are lists of texts")
	}
	made := webhook.IDTokenRules{
		Issuers: issuers, Audiences: audiences,
		Profile: text(given, "profile"), Leeway: seconds(given["leeway"]),
	}
	if party, ok := given["party"].(string); ok {
		made = made.WithParty(party)
	}
	if nonce, ok := given["nonce"].(string); ok {
		made = made.WithNonce(nonce)
	}
	if token, ok := given["access_token"].(string); ok {
		made = made.WithAccessToken(secret.New(token))
	}
	if code, ok := given["code"].(string); ok {
		made = made.WithCode(secret.New(code))
	}
	if age := seconds(given["max_age"]); age != nil {
		made = made.WithMaxAge(*age)
	}
	if lifetime := seconds(given["lifetime"]); lifetime != nil {
		made = made.WithLifetime(*lifetime)
	}
	made.RequireHashes, _ = given["require_hashes"].(bool)
	if algorithms, ok := vectors.Texts(given["algorithms"]); ok && given["algorithms"] != nil {
		made.Algorithms = algorithms
	}
	if bits, ok := given["fewest_rsa_bits"]; ok {
		count, err := strconv.ParseUint(fmt.Sprint(bits), 10, 64)
		if err != nil {
			return made, err
		}
		made.FewestRSABits = &count
	}
	if claims, ok := given["claims"].(map[string]any); ok {
		for name, pattern := range claims {
			written, _ := pattern.(string)
			made = made.WithClaim(name, written)
		}
	}
	return made, nil
}

// delivered is the delivery a vector writes, verified by a clock stopped
// at its now.
func delivered(ctx context.Context, given map[string]any) (*webhook.Verified, error) {
	now, err := moment(given["now"])
	if err != nil {
		return nil, err
	}
	clock := stopped(now)
	if held, ok := given["openid"].(map[string]any); ok {
		keys, err := jwks(held["jwks"])
		if err != nil {
			return nil, err
		}
		return webhook.VerifyToken(ctx, webhook.PushedToken{
			Headers: headers(given["headers"]), JWKS: keys,
			Audience: text(held, "audience"), Email: text(held, "email"), Clock: clock,
		})
	}
	if held, ok := given["id_token"].(map[string]any); ok {
		made, err := rules(held)
		if err != nil {
			return nil, err
		}
		token := secret.New(text(held, "token"))
		if held["screen"] == true {
			if _, err := webhook.ScreenIDToken(ctx, token, made, clock); err != nil {
				return nil, err
			}
		}
		keys, err := jwks(held["jwks"])
		if err != nil {
			return nil, err
		}
		checked, err := webhook.CheckIDToken(ctx, token, keys, made, clock)
		if err != nil {
			return nil, err
		}
		verified, err := checked.Verified(ctx)
		return once(ctx, given, verified, err)
	}
	if held, ok := given["bot_framework"].(map[string]any); ok {
		keys, err := jwks(held["jwks"])
		if err != nil {
			return nil, err
		}
		framed, err := webhook.CheckBotFramework(ctx, webhook.Activity{
			Headers: headers(given["headers"]), JWKS: keys,
			AppID: text(held, "app_id"), Channel: text(held, "channel"), Clock: clock, Cloud: text(held, "cloud"),
		})
		if err != nil {
			return nil, err
		}
		verified, err := framed.Verified(ctx)
		return once(ctx, given, verified, err)
	}
	body, ok := vectors.Body(given, "body")
	if !ok {
		return nil, fmt.Errorf("the delivery has no body")
	}
	listed, _ := given["keys"].([]any)
	keys := make([]webhook.Key, 0, len(listed))
	for _, one := range listed {
		keys = append(keys, key(one))
	}
	delivery := webhook.Delivery{
		Body: body, Headers: headers(given["headers"]), Keys: keys, Clock: clock,
		Vendor: text(given, "vendor"), Method: text(given, "method"), URL: text(given, "url"),
		Tolerance: tolerance(given["tolerance"]), MostSignatures: most(given["most_signatures"]),
	}
	if written, ok := given["scheme"]; ok {
		if delivery.Scheme, err = scheme(written); err != nil {
			return nil, err
		}
	}
	verified, err := webhook.Verify(ctx, delivery)
	return once(ctx, given, verified, err)
}

// proven is what proved a delivery, as a vector writes it.
func proven(verified *webhook.Verified) map[string]any {
	id, ok := verified.ID()
	answer := map[string]any{"proof": verified.Proof(), "id": nil, "key": nil, "digest": nil}
	if ok {
		answer["id"] = id
	}
	if key, ok := verified.Key(); ok {
		answer["key"] = key
	}
	if digest, ok := verified.Digest(); ok {
		answer["digest"] = digest
	}
	return answer
}

// keyless is answer with no key named: a delivery signed again is signed
// with the test's own keys, so the key that held is not the vector's to say.
func keyless(answer any) any {
	whole, ok := answer.(map[string]any)
	if !ok {
		return answer
	}
	proven, ok := whole["ok"].(map[string]any)
	if !ok {
		return answer
	}
	kept := map[string]any{}
	for name, value := range proven {
		if name != "key" {
			kept[name] = value
		}
	}
	return map[string]any{"ok": kept}
}

// signer is the key a vector of sign/ signs with.
func signer(given any) webhook.Signer {
	held := vectors.Object(given)
	if pem, ok := held["pem"].(string); ok {
		if id, ok := held["id"].(string); ok {
			return webhook.NewPrivateKeyWithID(secret.New(pem), id)
		}
		return webhook.NewPrivateKey(secret.New(pem))
	}
	return key(held)
}

// signing is the headers a vector of sign/ is signed with.
func signing(ctx context.Context, given map[string]any) ([]webhook.Header, error) {
	body, ok := vectors.Body(given, "body")
	if !ok {
		return nil, fmt.Errorf("the delivery has no body")
	}
	at, err := moment(given["at"])
	if err != nil {
		return nil, err
	}
	made := webhook.Signing{
		Body: body, Key: signer(given["key"]), At: at,
		Vendor: text(given, "vendor"), ID: text(given, "id"), Method: text(given, "method"), URL: text(given, "url"),
	}
	if written, ok := given["scheme"]; ok {
		if made.Scheme, err = scheme(written); err != nil {
			return nil, err
		}
	}
	return webhook.Sign(ctx, made)
}

// pairs is headers as a vector writes them.
func pairs(headers []webhook.Header) [][]string {
	written := make([][]string, 0, len(headers))
	for _, header := range headers {
		written = append(written, []string{header.Name, header.Value})
	}
	return written
}

// endorsement is the keys of the set an `endorsement` vector writes,
// endorsed for its channel and passed over, or the kind of the refusal.
func endorsement(ctx context.Context, given map[string]any) (any, error) {
	keys, err := jwks(given["jwks"])
	if err != nil {
		return nil, err
	}
	sorted, err := webhook.BotFrameworkEndorsement(ctx, keys, text(given, "channel"))
	var refused *webhook.RefusedError
	if errors.As(err, &refused) {
		return map[string]any{"error": refused.Kind()}, nil
	}
	if err != nil {
		return nil, err
	}
	endorsed := make([]any, 0, len(sorted.Endorsed))
	for _, id := range sorted.Endorsed {
		if id == nil {
			endorsed = append(endorsed, nil)
			continue
		}
		if sorted.PassesOver(*id) {
			return nil, fmt.Errorf("the key %q is endorsed and passed over", *id)
		}
		endorsed = append(endorsed, *id)
	}
	passed := make([]any, 0, len(sorted.PassedOver))
	for _, id := range sorted.PassedOver {
		if !sorted.PassesOver(id) {
			return nil, fmt.Errorf("the key %q is passed over, and not said to be", id)
		}
		passed = append(passed, id)
	}
	return map[string]any{"ok": map[string]any{"endorsed": endorsed, "passed_over": passed}}, nil
}

// answer is what this package answers for given.
func answer(ctx context.Context, given map[string]any) (any, error) {
	if held, ok := given["endorsement"].(map[string]any); ok {
		return endorsement(ctx, held)
	}
	if held, ok := given["sign"].(map[string]any); ok {
		signed, err := signing(ctx, held)
		var refused *webhook.UnsignedError
		if errors.As(err, &refused) {
			return map[string]any{"error": refused.Kind()}, nil
		}
		if err != nil {
			return nil, err
		}
		return map[string]any{"ok": pairs(signed)}, nil
	}
	verified, err := delivered(ctx, given)
	var refused *webhook.RefusedError
	if errors.As(err, &refused) {
		if refused.Timing == "" {
			return map[string]any{"error": refused.Kind()}, nil
		}
		return map[string]any{"error": refused.Kind(), "timing": string(refused.Timing)}, nil
	}
	if err != nil {
		return nil, err
	}
	if verified.Scheme() != asked(given) {
		return nil, fmt.Errorf("the delivery names the scheme %q, and was checked under %q", verified.Scheme(), asked(given))
	}
	return map[string]any{"ok": proven(verified)}, nil
}

// asked is the name of the scheme a vector's delivery is checked under: its
// vendor, the header of the scheme it describes, or `openid` for a token.
func asked(given map[string]any) string {
	if vendor := text(given, "vendor"); vendor != "" {
		return vendor
	}
	if described, ok := given["scheme"].(map[string]any); ok {
		return text(described, "header")
	}
	return "openid"
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	vectors.AnswerEvery(t, vectors.Read(t, "webhook"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(vectors.WithoutSeams(one.Text), "webhook", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(t.Context(), given)
		return expected, answered, err
	})
}

// signedAt is the time a delivery's headers carry, as Unix seconds or,
// where it is too large to be seconds, milliseconds: the first a header
// carries, as headerStamp reads one.
func signedAt(carried []webhook.Header) (time.Time, bool) {
	for _, header := range carried {
		found, ok := headerStamp(header)
		if !ok {
			continue
		}
		if found > 100_000_000_000 {
			return time.UnixMilli(found).UTC(), true
		}
		return time.Unix(found, 0).UTC(), true
	}
	return time.Time{}, false
}

// headerStamp is the number one header carries as a time: the whole of a
// header of its own, named for a timestamp, its first `t=` entry that is
// one, or what stands before its `;`.
func headerStamp(header webhook.Header) (int64, bool) {
	if strings.Contains(strings.ToLower(header.Name), "timestamp") {
		return stampDigits(header.Value)
	}
	for _, entry := range strings.Split(header.Value, ",") {
		if stamp, isStamp := strings.CutPrefix(strings.TrimSpace(entry), "t="); isStamp {
			if found, ok := stampDigits(stamp); ok {
				return found, true
			}
		}
	}
	if before, _, cut := strings.Cut(header.Value, ";"); cut {
		return stampDigits(before)
	}
	return 0, false
}

// stampDigits is text as a whole number, where it is digits alone.
func stampDigits(text string) (int64, bool) {
	if text == "" || strings.Trim(text, "0123456789") != "" {
		return 0, false
	}
	value, err := strconv.ParseInt(text, 10, 64)
	return value, err == nil
}

// signedAgain is the delivery of given signed again, each time with a key
// it is to be verified with, and those keys.
func signedAgain(t *testing.T, given map[string]any) ([][2]any, error) {
	made, err := resigning(given)
	if err != nil {
		return nil, err
	}
	keys, _ := given["keys"].([]any)
	if slices.Contains(ed25519, made.Vendor) {
		return signedByRFC8032(t, made, keys)
	}
	return signedByEach(t.Context(), made, keys)
}

// resigning is how the delivery of given is signed again, but for its
// key: at the time its headers carry, or else at its now, under its vendor
// or its scheme, to what it is sent to, with the id of the delivery its
// headers carry.
func resigning(given map[string]any) (webhook.Signing, error) {
	carried := headers(given["headers"])
	at, ok := signedAt(carried)
	if !ok {
		now, err := moment(given["now"])
		if err != nil {
			return webhook.Signing{}, err
		}
		at = now
	}
	body, ok := vectors.Body(given, "body")
	if !ok {
		return webhook.Signing{}, fmt.Errorf("the delivery has no body")
	}
	made := webhook.Signing{Body: body, At: at, Vendor: text(given, "vendor"), Method: text(given, "method"), URL: text(given, "url")}
	if written, ok := given["scheme"]; ok {
		var err error
		if made.Scheme, err = scheme(written); err != nil {
			return webhook.Signing{}, err
		}
	}
	for _, header := range carried {
		if strings.EqualFold(header.Name, "webhook-id") {
			made.ID = header.Value
			break
		}
	}
	return made, nil
}

// signedByRFC8032 is made signed with RFC 8032's first key, named by the
// first id keys holds, and the key that verifies it: its public half, as
// the vendor's scheme writes one.
func signedByRFC8032(t *testing.T, made webhook.Signing, keys []any) ([][2]any, error) {
	var named any
	private := webhook.NewPrivateKey(secret.New(pem(t)))
	for _, one := range keys {
		if id, ok := vectors.Object(one)["id"].(string); ok {
			named, private = id, webhook.NewPrivateKeyWithID(secret.New(pem(t)), id)
			break
		}
	}
	made.Key = private
	written, err := webhook.Sign(t.Context(), made)
	if err != nil {
		return nil, err
	}
	verifying := public
	if made.Vendor != "discord" {
		raw, _ := hex.DecodeString(public)
		verifying = "whpk_" + base64.StdEncoding.EncodeToString(raw)
	}
	return [][2]any{{pairs(written), []any{map[string]any{"secret": verifying, "id": named}}}}, nil
}

// signedByEach is made signed with each of keys that signs it, and keys,
// which verify each.
func signedByEach(ctx context.Context, made webhook.Signing, keys []any) ([][2]any, error) {
	var again [][2]any
	for _, one := range keys {
		made.Key = key(one)
		written, err := webhook.Sign(ctx, made)
		var refused *webhook.UnsignedError
		if errors.As(err, &refused) && refused.Kind() == "unusable_key" {
			continue
		}
		if err != nil {
			return nil, err
		}
		again = append(again, [2]any{pairs(written), keys})
	}
	return again, nil
}

func TestEverySignedDeliveryIsSignedAgainToTheSameAnswer(t *testing.T) {
	signed, reproduced := map[string]int{}, map[string]int{}
	for _, one := range vectors.Read(t, "webhook") {
		given, expected, err := vectors.Vector(vectors.WithoutSeams(one.Text), "webhook", one.Name)
		if err != nil {
			t.Fatalf("%s: %v", one.Name, err)
		}
		if signsAgain(given, expected) {
			resigned(t, one.Name, given, expected, signed, reproduced)
		}
	}
	named, err := webhook.Vendors(t.Context())
	if err != nil {
		t.Fatal(err)
	}
	for _, name := range named {
		if signsNothing(t.Context(), name) {
			continue
		}
		if signed[name] == 0 {
			t.Errorf("%s is signed by no vector", name)
		}
		if !slices.Contains(ed25519, name) && reproduced[name] == 0 {
			t.Errorf("%s is signed as no vector carries it", name)
		}
	}
}

// signsAgain answers whether a vector is a delivery that its keys verify
// as signed, which is signed again.
func signsAgain(given map[string]any, expected any) bool {
	for _, field := range []string{"openid", "id_token", "bot_framework", "sign", "endorsement"} {
		if _, ok := given[field]; ok {
			return false
		}
	}
	return vectors.Object(vectors.Object(expected)["ok"])["proof"] == "signed"
}

// resigned signs the delivery of the case named again, each time verified
// to the answer expected, and counts each under its vendor in signed, and
// in reproduced where the headers written are ones the delivery carries.
func resigned(t *testing.T, name string, given map[string]any, expected any, signed, reproduced map[string]int) {
	t.Helper()
	vendor := text(given, "vendor")
	if vendor == "" {
		vendor = "own"
	}
	carried := pairs(headers(given["headers"]))
	again, err := signedAgain(t, given)
	if err != nil || len(again) == 0 {
		t.Fatalf("%s: no key signs it: %v", name, err)
	}
	for _, pair := range again {
		written := pair[0].([][]string)
		answered, err := answer(t.Context(), resent(given, written, pair[1]))
		normal, errNormal := vectors.Normal(answered)
		if err != nil || errNormal != nil || !vectors.Equal(keyless(normal), keyless(expected)) {
			t.Fatalf("%s: signed again, it is answered %v: %v", name, answered, err)
		}
		signed[vendor]++
		if carries(carried, written) {
			reproduced[vendor]++
		}
	}
}

// resent is the delivery of given with the headers written, and the keys
// that verify them.
func resent(given map[string]any, written [][]string, keys any) map[string]any {
	sent := map[string]any{}
	for field, value := range given {
		sent[field] = value
	}
	listed := make([]any, 0, len(written))
	for _, header := range written {
		listed = append(listed, []any{header[0], header[1]})
	}
	sent["headers"], sent["keys"] = listed, keys
	return sent
}

// carries answers whether every header written is one of those carried,
// its name in either case and its value as it is.
func carries(carried, written [][]string) bool {
	for _, header := range written {
		if !slices.ContainsFunc(carried, func(own []string) bool {
			return strings.EqualFold(own[0], header[0]) && own[1] == header[1]
		}) {
			return false
		}
	}
	return true
}

// signsNothing answers whether the scheme of vendor signs nothing, which
// it tells by refusing a key as presented.
func signsNothing(ctx context.Context, vendor string) bool {
	_, err := webhook.Sign(ctx, webhook.Signing{Key: webhook.NewKey(secret.New("x")), At: time.Unix(0, 0).UTC(), Vendor: vendor})
	var refused *webhook.UnsignedError
	return errors.As(err, &refused) && refused.Kind() == "presented"
}

func TestTheConstantsAreTheCrates(t *testing.T) {
	tables := vectors.Tables(t, "webhook")
	named, err := webhook.Vendors(t.Context())
	if held, ok := vectors.Texts(tables["VENDORS"]); err != nil || !ok || !slices.Equal(held, named) {
		t.Fatalf("the vendors are %v, and the crate's %v: %v", named, tables["VENDORS"], err)
	}
	first := func(key string) []string {
		rows, _ := tables[key].([]any)
		names := make([]string, 0, len(rows))
		for _, row := range rows {
			listed, _ := row.([]any)
			if len(listed) > 0 {
				name, _ := listed[0].(string)
				names = append(names, name)
			}
		}
		return names
	}
	reasons := make([]string, 0)
	for _, reason := range webhook.Reasons() {
		reasons = append(reasons, string(reason))
	}
	if !slices.Equal(reasons, first("REFUSALS")) {
		t.Fatalf("the reasons are %v, and the crate's %v", reasons, first("REFUSALS"))
	}
	timings := make([]string, 0)
	for _, timing := range webhook.Timings() {
		timings = append(timings, string(timing))
	}
	if !slices.Equal(timings, first("TIMINGS")) {
		t.Fatalf("the timings are %v, and the crate's %v", timings, first("TIMINGS"))
	}
	if most, ok := vectors.Int(tables["MOST_SIGNATURES"]); !ok || most != webhook.MostSignatures {
		t.Fatalf("the most signatures are %d, and the crate's %v", webhook.MostSignatures, tables["MOST_SIGNATURES"])
	}
	if most, ok := vectors.Int(tables["MOST_TOLERANCE"]); !ok || time.Duration(most)*time.Second != webhook.MostTolerance {
		t.Fatalf("the most tolerance is %v, and the crate's %v seconds", webhook.MostTolerance, tables["MOST_TOLERANCE"])
	}
}

// documented is each constant of the type named typed that webhook.go
// declares, as its value and what its comment says after its name.
func documented(t *testing.T, typed string) [][2]string {
	t.Helper()
	file, err := parser.ParseFile(token.NewFileSet(), "webhook.go", nil, parser.ParseComments)
	if err != nil {
		t.Fatal(err)
	}
	var found [][2]string
	ast.Inspect(file, func(node ast.Node) bool {
		constant, ok := node.(*ast.ValueSpec)
		if !ok {
			return true
		}
		if of, ok := constant.Type.(*ast.Ident); !ok || of.Name != typed {
			return true
		}
		value, ok := constant.Values[0].(*ast.BasicLit)
		if !ok {
			t.Fatalf("%s is no literal", constant.Names[0])
		}
		name, err := strconv.Unquote(value.Value)
		if err != nil {
			t.Fatal(err)
		}
		said := strings.Join(strings.Fields(constant.Doc.Text()), " ")
		found = append(found, [2]string{name, strings.TrimPrefix(said, constant.Names[0].Name+": ")})
		return true
	})
	return found
}

func TestWhatAReasonSaysIsWhatTheCratesCatalogDoes(t *testing.T) {
	tables := vectors.Tables(t, "webhook")
	for _, one := range []struct{ typed, key, before string }{
		{"Reason", "REFUSALS", ""},
		{"Timing", "TIMINGS", "it "},
	} {
		rows, _ := tables[one.key].([]any)
		held := make([][2]string, 0, len(rows))
		for _, row := range rows {
			listed, ok := vectors.Texts(row)
			if !ok || len(listed) != 2 {
				t.Fatalf("%v is no name with what it says", row)
			}
			held = append(held, [2]string{listed[0], one.before + listed[1] + "."})
		}
		if said := documented(t, one.typed); !slices.Equal(said, held) {
			t.Fatalf("the comments of %s say %q, and the crate %q", one.typed, said, held)
		}
	}
}

func TestTheVendorsAreAskedOnceAndEachCallerHoldsItsOwnList(t *testing.T) {
	first, err := webhook.Vendors(t.Context())
	if err != nil || len(first) == 0 {
		t.Fatalf("the engine names the vendors %v: %v", first, err)
	}
	kept := slices.Clone(first)
	first[0] = "changed by a caller"
	again, err := webhook.Vendors(t.Context())
	if err != nil || !slices.Equal(again, kept) {
		t.Fatalf("the vendors are %v the second time, and %v the first: %v", again, kept, err)
	}
}
