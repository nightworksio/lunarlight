package egress_test

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/egress"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/secret"
)

// Every vector of vectors/egress/ the bridge answers, through this package
// as the bridge's own runner answers it: the dials and the WebSocket
// handshakes a policy judges, with every name it looks up answered from
// the vector's names, and the ranges refused as internal. A proxy's URL and
// a list of pins are marked as the bridge's to pass over, and a client's
// requests and a proxy's tunnel as the crate's alone, so [vectors.Shared]
// reads none of them.

// texts is the texts of value, nil where it is null.
func texts(value any) []string {
	held, _ := vectors.Texts(value)
	if value == nil {
		return nil
	}
	if held == nil {
		return []string{}
	}
	return held
}

// policy is the policy a vector writes.
func policy(given map[string]any) egress.Policy {
	outward, _ := given["outward"].(string)
	special, _ := given["special_use"].(string)
	var hosts egress.Hosts
	if named := texts(given["hosts"]); named != nil {
		hosts = egress.OnlyTo(named...)
	}
	return egress.Policy{
		Outward: egress.Outward(outward), Hosts: hosts,
		SpecialUse: egress.SpecialUse(special), OneLabel: texts(given["one_label"]), Own: texts(given["own"]),
	}
}

// resolver answers from names: the addresses a name stands for, nothing
// for a name it does not hold, and a failure for one it fails. A name
// carries no case, so it is looked up whatever case the host is asked in.
func resolver(names map[string]any) egress.Resolver {
	return func(_ context.Context, host string) ([]string, error) {
		var found any
		for name, answer := range names {
			if strings.EqualFold(name, host) {
				found = answer
				break
			}
		}
		switch held := found.(type) {
		case nil:
			return []string{}, nil
		case string:
			return nil, errors.New(held)
		default:
			return texts(held), nil
		}
	}
}

// token is the secret a connection carries, under the name and bound to the
// hosts bound says, or under none and to nothing where it is nil.
func token(ctx context.Context, bound map[string]any) (secret.Secret, error) {
	if bound == nil {
		return secret.New("tok-4f9a"), nil
	}
	name, _ := bound["name"].(string)
	hosts, err := secret.NewBound(ctx, texts(bound["hosts"])...)
	if err != nil {
		return secret.Secret{}, err
	}
	if bound["plain"] == true {
		hosts = hosts.OverPlain()
	}
	return secret.NewNamed(name, "tok-4f9a").BoundTo(hosts), nil
}

// refusal is what a vector says of err, which refuses for kind: a secret that
// may not go there is refused by its name in bound, and why.
func refusal(kind string, err error, bound map[string]any) (any, error) {
	var said *secret.Misdirected
	if kind != "misdirected" {
		return map[string]any{"error": kind}, nil
	}
	if !errors.As(err, &said) {
		return nil, fmt.Errorf("the refusal says nothing of the secret: %w", err)
	}
	if named, _ := said.Secret(); named != bound["name"] {
		return nil, fmt.Errorf("the refusal names %v and not %v", named, bound["name"])
	}
	return map[string]any{"error": kind, "reason": string(said.Reason())}, nil
}

// answer is what this package answers for the vector of name.
func answer(ctx context.Context, name string, given map[string]any) (any, error) {
	kind, _, _ := strings.Cut(name, "/")
	if kind == "ranges" {
		ranges, err := egress.InternalRanges(ctx)
		return map[string]any{"ok": ranges}, err
	}
	judge, err := egress.New(ctx, policy(vectors.Object(given["policy"])))
	if err != nil {
		return nil, err
	}
	defer judge.Close()
	resolve := resolver(vectors.Object(given["names"]))
	held := texts(given["held"])
	bound, _ := given["bound"].(map[string]any)
	carried, err := token(ctx, bound)
	if err != nil {
		return nil, err
	}
	var passed egress.Passed
	switch kind {
	case "dial":
		host, _ := given["host"].(string)
		port, _ := vectors.Int(given["port"])
		tls, _ := given["tls"].(bool)
		passed, err = judge.Dialing(ctx, egress.Dial{Host: host, Port: uint16(port), TLS: tls, Cleartext: given["cleartext"] == true, Writes: []secret.Secret{carried}, Held: held}, resolve)
	case "handshake":
		url, _ := given["url"].(string)
		cleartext, _ := given["cleartext"].(bool)
		var headers []secret.Header
		if given["signed"] == true {
			headers = append(headers, secret.Header{Name: "authorization", Value: secret.TextOf(secret.Of(carried))})
		}
		handshake := egress.Handshake{URL: secret.TextOf(secret.Plain(url)), Headers: headers, Cleartext: cleartext, Held: held}
		passed, err = judge.Opening(ctx, handshake, resolve)
	default:
		return nil, fmt.Errorf("%s is no kind of case the engine answers", name)
	}
	var refused *egress.RefusedError
	if errors.As(err, &refused) {
		return refusal(refused.Kind(), err, bound)
	}
	if errors.Is(err, lunarlight.ErrRequest) {
		return map[string]any{"error": lunarlight.Request}, nil
	}
	if err != nil {
		return nil, err
	}
	answered := map[string]any{"addresses": passed.Addresses}
	if kind == "dial" {
		answered["host"] = passed.Host
	} else {
		answered["url"] = passed.URL.Expose()
	}
	return map[string]any{"ok": answered}, nil
}

func TestEveryDialHandshakeAndRangeIsAnsweredAsItExpects(t *testing.T) {
	vectors.AnswerEvery(t, vectors.Shared(t, "egress"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "egress", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(t.Context(), one.Name, given)
		return expected, answered, err
	})
}
