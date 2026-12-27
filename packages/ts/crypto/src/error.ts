// Why a key could not be read.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** Why a key could not be read, by its name in every language. */
export type Reason = 'armour' | 'encoding' | 'json' | 'unsupported' | 'invalid' | 'too_large';

/** What each reason means, as the end of a sentence. */
const SAID: Readonly<Record<Reason, () => Message>> = {
    armour: () => messages.reasonArmour(),
    encoding: () => messages.reasonEncoding(),
    json: () => messages.reasonJson(),
    unsupported: () => messages.reasonUnsupported(),
    invalid: () => messages.reasonInvalid(),
    too_large: () => messages.reasonTooLarge(),
};

/**
 * A key that could not be read: why, and the name of the secret it was read from, where it has
 * one. It never quotes the key. A key that cannot be read is a value that is wrong, so it is a
 * `TypeError`.
 */
export class KeyError extends TypeError implements Says {
    override readonly name = 'KeyError';
    /** Why the key could not be read. */
    readonly kind: Reason;
    /** The name of the secret the key was read from, where it has one. */
    readonly secretName: string | undefined;
    /** What it says, in no language. */
    readonly said: Said;

    constructor(kind: Reason, secretName?: string) {
        const message = messages.unread(theKey(secretName), SAID[kind]());
        super(message.english);
        this.kind = kind;
        this.secretName = secretName;
        this.said = message.said;
    }

    /** The same error, naming the secret the key was read from. */
    named(secretName: string | undefined): KeyError {
        return new KeyError(this.kind, secretName);
    }
}

/** Runs `read`, naming any key it refuses after the secret `name`. */
export function naming<T>(name: string | undefined, read: () => T): T {
    try {
        return read();
    } catch (error) {
        throw error instanceof KeyError ? error.named(name) : error;
    }
}

/** The key as a message names it: by the secret it was read from, where that has a name. */
export function theKey(secretName: string | undefined): Message {
    return secretName === undefined ? messages.keyUnnamed() : messages.keyNamed(secretName);
}
