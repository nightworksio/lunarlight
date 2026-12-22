/**
 * Whether the 32 bytes `point`, an Ed25519 point as it is written, its `y` least byte first and the
 * sign of its `x` in the top bit, are a point a strict verifier refuses, in a key or as the first
 * half of a signature: one of small order, or one whose coordinate is not reduced. Either sign of a
 * point is refused alike; bytes of another length are no point, and the verifier refuses them
 * itself.
 */
export declare function ed25519Weak(point: Uint8Array): boolean;
