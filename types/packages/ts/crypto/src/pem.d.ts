import type { Bytes } from '../../bytes/src/index.ts';
import { Secret, type SecretBytes } from '../../secret/src/index.ts';
/** Why a block is not written or not read: the name it has in every language. */
export type PemReason = 'armour' | 'label' | 'private';
/** Why a block is not written or not read. It names what is wrong and never a part of the block. */
export declare class PemError extends TypeError {
    readonly name = "PemError";
    readonly kind: PemReason;
    constructor(kind: PemReason);
}
/** One PEM block that was read: its label and the DER it holds. */
export interface Pem {
    readonly label: string;
    readonly der: Bytes;
}
/**
 * The PEM block of `der` labelled `label`, such as `CERTIFICATE` or `PUBLIC KEY`, in lines of 64
 * characters, each ending with a line feed.
 *
 * @throws {@link PemError} `label` where the label is not one RFC 7468 allows, and `private` where it
 * names a private key.
 */
export declare function armour(label: string, der: Bytes): string;
/**
 * The `PRIVATE KEY` block of the PKCS#8 private key `der` (RFC 5958), in lines of 64 characters,
 * each ending with a line feed: a secret named as `der` is, which the caller exposes to write it
 * out.
 *
 * The DER is written as it is handed over, unread, so a key of any algorithm has its block, one
 * `PrivateKey` does not read among them; a key it reads is written by `PrivateKey.toPem` alike.
 */
export declare function armourPrivate(der: SecretBytes): Secret;
/**
 * The one PEM block that is the whole of `text`, with only white space around it. A private key's
 * block is refused before its body is decoded.
 *
 * @throws {@link PemError} `armour` where `text` is not one block or its body is not base64,
 * `label` where its label is not one RFC 7468 allows, and `private` where it names a private key.
 */
export declare function unarmour(text: string): Pem;
