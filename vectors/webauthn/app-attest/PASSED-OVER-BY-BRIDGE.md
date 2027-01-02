# Not carried by the bridge

These vectors check Apple's App Attest. The bridge carries the passkey
ceremonies and not Apple's App Attest, which a package checks with its
own code, so its runner passes over every vector below this directory.
The crate's runner and the TypeScript package answer them.
