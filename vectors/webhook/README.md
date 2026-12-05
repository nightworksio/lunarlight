# Webhook vectors

What `input` and `expect` hold for `lunarlight-webhook`. The format around
them is in [`vectors/README.md`](../README.md).

## Seams

A secret scanner reads a key or a token here as a real one, so a string may
have a seam in it, `<>`, where the scanner would otherwise match. **A runner
removes every `<>` from every string of `input` and of `expect` before it uses
them.**

Every key is either invented or printed in a vendor's public documentation,
and [`.docs/webhook-vendors.md`](../../.docs/webhook-vendors.md) says which.
Check a new one with `gitleaks dir vectors/webhook`.

The tokens of the `openid` vectors are signed with RSA keys made for these
vectors alone, which are test keys with no other use. Only their public
halves are here, as each vector's `jwks`.

## The input

| Key | What it holds |
|-----|---------------|
| `vendor` | The vendor's name in the catalogue. |
| `scheme` | In place of `vendor`, a scheme the caller describes: `{ "kind": "body", "header", "prefix", "hash", "encoding" }`, `{ "kind": "stamped", "header" }` or `{ "kind": "token", "header" }`. |
| `headers` | A list of `[name, value]`, because a header may come twice. |
| `body`, or `body_base64` | The body, as text or as bytes. |
| `keys` | A list of `{ "secret", "id" }`. `id` may be left out. |
| `now` | When the delivery was received. |
| `method`, `url` | How it was sent, for a vendor that signs that. |
| `seen` | Where it is present, the delivery is also asked to be new, of a store that has seen these ids. |
| `openid` | In place of `vendor` and `keys`, `{ "jwks", "audience", "email" }`: the delivery carries Google's signed token. |

## The answer

`{ "ok": { "proof", "id" } }`. `proof` is `signed` where the vendor signed the
body, and `presented` where a credential came with it and nothing signs it.
`id` is `<scheme>:<id>`, with the id the vendor signed or else the SHA-256 of
everything it signed, in hex. It is `null` where nothing was signed.

An error's kind is the name of the refusal in `snake_case`.
