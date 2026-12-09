/**
 * Ed25519 signed and verified with WebCrypto, as strictly as the Rust crate
 * `lunarlight-crypto-rustcrypto` checks it, and keys agreed and push messages sealed with it, byte
 * for byte as that crate writes them, for the keys `@nightworksio/lunarlight-crypto` reads.
 *
 * - {@link ed25519Verifies} refuses what a strict verifier refuses before WebCrypto is asked, and
 *   {@link ed25519Weak} says which points those are.
 * - {@link ed25519Signed} signs with the seed a private key exposes.
 * - {@link agreed} and {@link agreementPublic} are ECDH on P-256, and {@link sealPush} and
 *   {@link openPush} seal and open a Web Push message as RFC 8291 has it, in RFC 8188's
 *   `aes128gcm` coding, which {@link sealCoded} and {@link openCoded} are alone.
 */

export { agreed, agreementPublic } from './agreement.ts';
export { ed25519Signed, ed25519Verifies, ed25519Weak } from './ed25519.ts';
export {
    FEWEST_RECORD_BYTES,
    MOST_PUSH_BYTES,
    PUSH_RECORD_SIZE,
    type Random,
    openCoded,
    openPush,
    sealCoded,
    sealPush,
} from './push.ts';
