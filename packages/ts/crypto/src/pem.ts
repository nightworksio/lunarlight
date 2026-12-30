// The PEM armour keys and certificates travel in (RFC 7468), written and read for anything public,
// as `lunarlight-crypto` makes it public as its `pem` module. Exported as `pem`.
//
// A block whose label names a private key is refused by both, as `private`: its DER would sit in a
// plain string or array, which prints what it holds. A private key is read and written by
// `PrivateKey`, which keeps it in a `Secret`, and `armourPrivate` writes the block of a PKCS#8 key
// of any kind from one secret into another.
//
// A label is what RFC 7468 allows (section 3): printable ASCII, with a single space or hyphen
// between two other characters. A block is written in lines of 64 characters, and read as the one
// block that is the whole of the text, with nothing around it but white space.

import type { Bytes } from '@nightworksio/lunarlight-shared';
import type { Secret, SecretBytes } from '@nightworksio/lunarlight-secret';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';
import { PRIVATE_KEY, armour as armoured, unarmour as unarmoured } from './der.ts';

/** Why a block is not written or not read: the name it has in every language. */
export type PemReason = 'armour' | 'label' | 'private';

/** What each refusal means. */
const SAID: Readonly<Record<PemReason, () => Message>> = {
    armour: () => messages.pemArmour(),
    label: () => messages.pemLabel(),
    private: () => messages.pemPrivate(),
};

/** Why a block is not written or not read. It names what is wrong and never a part of the block. */
export class PemError extends TypeError implements Says {
    override readonly name = 'PemError';
    readonly kind: PemReason;
    /** What it says, in no language. */
    readonly said: Said;

    constructor(kind: PemReason) {
        const message = SAID[kind]();
        super(message.english);
        this.kind = kind;
        this.said = message.said;
    }
}

/** One PEM block that was read: its label and the DER it holds. */
export interface Pem {
    readonly label: string;
    readonly der: Bytes;
}

/**
 * What every label that names a private key ends with: PKCS#8's, PKCS#1's and SEC1's and an
 * encrypted PKCS#8 key's, and the `PGP PRIVATE KEY BLOCK` a secret key of PGP is armoured in (RFC
 * 9580, section 6.2).
 */
const PRIVATE = ['PRIVATE KEY', 'PRIVATE KEY BLOCK'];

/**
 * The PEM block of `der` labelled `label`, such as `CERTIFICATE` or `PUBLIC KEY`, in lines of 64
 * characters, each ending with a line feed.
 *
 * @throws {@link PemError} `label` where the label is not one RFC 7468 allows, and `private` where it
 * names a private key.
 */
export function armour(label: string, der: Bytes): string {
    publicLabel(label);
    return armoured(der, label);
}

/**
 * The `PRIVATE KEY` block of the PKCS#8 private key `der` (RFC 5958), in lines of 64 characters,
 * each ending with a line feed: a secret derived from `der`, so named and bound as it is, which the
 * caller exposes to write it out.
 *
 * The DER is written as it is handed over, unread, so a key of any algorithm has its block, one
 * `PrivateKey` does not read among them; a key it reads is written by `PrivateKey.toPem` alike.
 */
export function armourPrivate(der: SecretBytes): Secret {
    return der.derivedText(armoured(der.expose(), PRIVATE_KEY));
}

/**
 * The one PEM block that is the whole of `text`, with only white space around it. A private key's
 * block is refused before its body is decoded.
 *
 * @throws {@link PemError} `armour` where `text` is not one block or its body is not base64,
 * `label` where its label is not one RFC 7468 allows, and `private` where it names a private key.
 */
export function unarmour(text: string): Pem {
    // The label is read alone first, so a private key's body is never decoded here.
    const label = unarmoured(text, false)?.[0];
    if (label === undefined) {
        throw new PemError('armour');
    }
    publicLabel(label);
    const der = unarmoured(text)?.[1];
    if (der === undefined) {
        throw new PemError('armour');
    }
    return { label, der };
}

/**
 * Refuses a label RFC 7468 does not allow (section 3), or one that names a private key: it allows
 * characters from `!` to `~` other than `-`, with a single space or hyphen between two of them, and
 * may be empty. Its characters and what stands between them are read apart, as a group repeated
 * over a label would take a frame of the stack for each character.
 */
function publicLabel(label: string): void {
    if (!/^[\x20-\x7e]*$/.test(label) || /^[ -]|[ -]$|[ -]{2}/.test(label)) {
        throw new PemError('label');
    }
    if (PRIVATE.some((end) => label.endsWith(end))) {
        throw new PemError('private');
    }
}
