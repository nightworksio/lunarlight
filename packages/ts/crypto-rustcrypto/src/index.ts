/**
 * Ed25519 signed and verified with WebCrypto, as strictly as the Rust crate
 * `lunarlight-crypto-rustcrypto` checks it, for the keys `@nightworksio/lunarlight-crypto` reads.
 *
 * - {@link ed25519Verifies} refuses what a strict verifier refuses before WebCrypto is asked, and
 *   {@link ed25519Weak} says which points those are.
 * - {@link ed25519Signed} signs with the seed a private key exposes.
 */

export { ed25519Signed, ed25519Verifies, ed25519Weak } from './ed25519.ts';
