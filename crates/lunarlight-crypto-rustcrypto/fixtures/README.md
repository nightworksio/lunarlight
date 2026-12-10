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

None of them is a credential.
