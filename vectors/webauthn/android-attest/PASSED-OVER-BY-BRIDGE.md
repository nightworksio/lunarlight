# Not carried by the bridge

These vectors check Android's key attestation. The bridge carries the
passkey ceremonies and not Android's key attestation, which a package
checks with its own code, so its runner passes over every vector below
this directory. The crate's runner and the TypeScript package answer
them.
