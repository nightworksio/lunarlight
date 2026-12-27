# Fixtures

Published signatures of Sigstore's, for the tests of this crate. Each is
public: a certificate, a log's entry and a signature over a file that is here
or that anybody can fetch. None holds a private key.

All but `private.root.json` are copied unchanged. They are from two projects
under the Apache License 2.0, which `LICENSE.txt` beside this file holds:
[`sigstore/sigstore-java`][java] at commit
`33bca50df04c856e4c4e250822cbb3ed6e8d17c5`, below
`sigstore-java/src/test/resources/dev/sigstore/samples/bundles/`, and
[`sigstore/sigstore-go`][go] at commit
`6d9f61911c6ffc67472e1ca3f80451492b10a39d`.

| File | What it is | Source |
|------|------------|--------|
| `artifact.txt` | The file the messages are signatures of | sigstore-java, `artifact.txt` |
| `message-p256.sigstore.json` | A signature on P-256, in Rekor v1 | sigstore-java, `PKIX_ECDSA_P256_SHA_256.sigstore.json` |
| `message-p384.sigstore.json` | The same on P-384 | sigstore-java, `PKIX_ECDSA_P384_SHA_384.sigstore.json` |
| `message-p521.sigstore.json` | The same on P-521, which is not checked here | sigstore-java, `PKIX_ECDSA_P521_SHA_512.sigstore.json` |
| `message-rsa.sigstore.json` | The same with RSA of 2048 bits | sigstore-java, `PKIX_RSA_PKCS1V15_2048_SHA256.sigstore.json` |
| `provenance-dsse.sigstore.json` | A build's provenance, as a `dsse` entry of Rekor v1 | sigstore-java, `bundle.dsse.sigstore` |
| `provenance-rekor-v2.sigstore.json` | One in Rekor v2, with a timestamp | sigstore-java, `bundle.dsse.rekor-v2.sigstore` |
| `provenance-intoto.sigstore.json` | One of an npm package, a bundle of version 0.1 with an `intoto` entry | sigstore-go, `pkg/testing/data/bundles/sigstore.js@2.0.0-provenance.sigstore.json` |
| `provenance-private.sigstore.json` | One of a private repository's, in no log | sigstore-java, `github-private-no-tlog/attestation.sigstore.json` |
| `public-good.root.json` | The trusted root of Sigstore's public instance | sigstore-go, `examples/trusted-root-public-good.json` |
| `private.root.json` | The trusted root of the instance private repositories are signed by | sigstore-java, the second line of `github-private-no-tlog/trusted_root.jsonl`, cut to the two authorities trusted when the bundle above was signed |

[java]: https://github.com/sigstore/sigstore-java
[go]: https://github.com/sigstore/sigstore-go
