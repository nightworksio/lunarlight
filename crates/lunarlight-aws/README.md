# lunarlight-aws

Layer 2, engines: AWS Signature Version 4, and where each AWS service is
reached.

Every AWS service takes a request signed with the caller's keys, and a
crate that reaches one through any `Http`
needs no SDK if it can sign. A signature is computed over the request as
AWS writes it again, part by part, and a part written another way is a
refusal with no word of which part differed. So the signing is here,
once, held to the test suite AWS publishes for it.

What is here:

- `Signer`, which signs a `Request` for one
  service in one region under the `Rules` that service reads, and
  hands over the `Signature` with each step it is made from. It
  presigns a URL too, as `Presign` says: the signature in its query,
  for whoever sends it without the keys until it expires.
- `Credentials`, every part a secret, read by the names the AWS SDKs
  read them by.
- `Endpoint`, a service's URL in its region's partition or at a URL
  the caller names, and `configured`, which reads the variables the
  SDKs read for one.
- `Error`, why a request cannot be signed or a service reached.

Nothing here reads a clock, the environment or the network: the caller
hands over the time, the variables and the client.

The answers are shared with any other implementation in `vectors/aws/`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
