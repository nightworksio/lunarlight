# Fixtures

Published example keys and signatures, for the tests of this crate and of
every implementation of its ports. None of them is a credential: each is
printed in an RFC for anyone to test against, or is the public half of a
key made for these tests whose private half was not kept.

| File | What it is | Source |
|------|------------|--------|
| `rfc7515-a1.json` | An `oct` JWK, a JWS signing input, and its HS256 signature | RFC 7515, appendix A.1 |
| `rfc7515-a2.json` | A private RSA JWK, a signing input, and its RS256 signature | RFC 7515, appendix A.2 |
| `rfc7515-a3.json` | A private EC JWK on P-256, a signing input, and an ES256 signature of it | RFC 7515, appendix A.3 |
| `rfc8037-a.json` | A private Ed25519 JWK, its thumbprint and the text hashed for it, a signing input, and its EdDSA signature | RFC 8037, appendices A.1 to A.4 |
| `rfc7517-a1.json` | A JWK set of a public EC key and a public RSA key | RFC 7517, appendix A.1 |
| `rfc7517-a2.json` | The same set with the private members | RFC 7517, appendix A.2 |
| `rfc7517-a3.json` | A JWK set of two `oct` keys | RFC 7517, appendix A.3 |
| `rfc7515-a2-*` | The key of `rfc7515-a2.json` as PKCS#8, PKCS#1, a `SubjectPublicKeyInfo` and a PKCS#1 public key | Written by OpenSSL from the JWK's numbers |
| `rfc7515-a3-*` | The key of `rfc7515-a3.json` as PKCS#8, RFC 5915's `ECPrivateKey` with its curve named, and a `SubjectPublicKeyInfo` | Written by OpenSSL from the JWK's numbers |
| `rfc8037-a-*` | The key of `rfc8037-a.json` as PKCS#8 and a `SubjectPublicKeyInfo`, its public key computed by OpenSSL | Written by OpenSSL from the seed |
| `ml-dsa-44-spki.pem`, `ml-dsa-65-spki.pem`, `ml-dsa-87-spki.pem` | An ML-DSA public key of each parameter set as a `SubjectPublicKeyInfo` | Made by OpenSSL 3.6 (`openssl genpkey -algorithm ML-DSA-44`), the private half dropped |
| `rfc8410-*` | An Ed25519 private key as PKCS#8 version 1, the same key as version 2 with an attribute and its public key, and a public key | RFC 8410, sections 10.1 and 10.3 |

The JSON files hold the RFC's values with the line breaks it prints them
with taken out. A file whose name ends in `.b64` is the base64 body of a PEM
block, or of DER, without the armour lines: a private key in PEM would be
taken for a leaked one by every scanner of secrets, so the tests put the
armour around it themselves.

The OpenSSL files were made with `openssl asn1parse -genconf` from the
JWK's numbers, then `openssl pkey` for each form, so they are written by
another implementation than the one under test.

The RFCs are © the IETF Trust and the persons identified as their authors,
and the examples are used under the IETF Trust's Legal Provisions (Revised
BSD License).
