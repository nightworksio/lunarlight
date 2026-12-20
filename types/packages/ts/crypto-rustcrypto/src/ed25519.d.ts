import { type Bytes } from '../../bytes/src/index.ts';
import { type PrivateKey, PublicKey } from '../../crypto/src/index.ts';
/** Whether `signature` is the Ed25519 signature of `message` by `key`. A key of another kind signed nothing. */
export declare function ed25519Verifies(key: PublicKey, message: Uint8Array<ArrayBuffer>, signature: Uint8Array<ArrayBuffer>): Promise<boolean>;
/**
 * The PKCS#8 every runtime imports the Ed25519 key `key` from, its seed after the crypto package's
 * prefix, and the public key `key` carries, where it carries one: the seed read as the crypto
 * package reads it, so that every way a key is written reads here as it does in every
 * implementation. Nothing where it is a key of another kind, or one that package's reader refuses.
 * The copies of the key it reads are wiped once it has.
 */
export declare function ed25519Imported(key: PrivateKey): {
    pkcs8: Uint8Array<ArrayBuffer>;
    carried: Bytes | undefined;
} | undefined;
/**
 * The Ed25519 signature of `message` by `key`, and nothing where it is a key of another kind or
 * one that carries a public key that does not check it: that key would sign what nobody checks.
 * The seed is written into the one PKCS#8 every runtime imports, which is wiped once it has signed.
 */
export declare function ed25519Signed(key: PrivateKey, message: Uint8Array<ArrayBuffer>): Promise<Bytes | undefined>;
