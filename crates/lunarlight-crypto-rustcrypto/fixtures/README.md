# Fixtures

`ml-dsa.json` holds ML-DSA signatures to check, each with the parameter
set, the public key, the context, the message and the signature in hex,
whether it holds, and where it is from:

- `acvp …`: cases of FIPS 204's own vectors, NIST's ACVP server's
  `ML-DSA-sigVer-FIPS204` test vectors (the external, pure interface), at
  commit `c719d09ba78c58c8a2083f0967c23fafb2e088bc` of
  `usnistgov/ACVP-Server`. For each parameter set, the case with the
  shortest message is taken of each reason a signature holds or does not,
  and of those with an empty context too. They are a work of the United
  States government, which is in the public domain.
- `openssl`: a signature of `the message every algorithm signs here`
  with an empty context, as COSE and X.509 make one, by a key of each
  parameter set that OpenSSL 3.6 made for these tests and whose private
  half was not kept. ACVP's cases with an empty context all fail to hold,
  so these are the ones that hold.

`pkcs12.json` holds PKCS#12 bundles to read: the password they are all
under, the private key in PKCS#8 and its certificate each of them holds,
another certificate that is not the key's, and each bundle in base64 with
the old algorithms it is read under. The key is RFC 8037's, of its
appendix A, and the certificates were signed by a key made for these tests
whose private half was not kept. `sha256_aes256`, `legacy`, `triple_des`
and `rc2_128` were written by OpenSSL 4.1's `pkcs12 -export`; the others,
whose choices its command line does not offer, were laid out by hand, each
value encrypted by its `enc`, and its `pkcs12` reads each.

None of them is a credential.
