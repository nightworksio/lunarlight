# Not carried by the TypeScript packages

These vectors seal, open and key libsodium's sealed box. Neither
`crypto` nor `crypto-rustcrypto` carries the sealed box, so the
TypeScript packages pass over every vector below this directory. The
crate's runner and PHP's extension answer them.
