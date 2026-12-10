// One SHA-256 of a named domain tag and a list of parts, each framed so that no two lists are the
// same bytes, and the buckets and rollouts read from one, as the Rust crate's `Parts`, `bucket` and
// `rollout` take them.

import { type Bytes, hex, Sha256, sha256, utf8 } from '@nightworksio/lunarlight-bytes';

/**
 * How each part, the tag first, is written before it is hashed, by the name the Rust crate gives
 * it: `netstring` is `<length in decimal>:<bytes>,` with no leading zero, and `little_endian` and
 * `big_endian` the length as eight bytes, least or most significant first, then the bytes. Every
 * framing is prefix-free, so no two lists of parts are the same bytes. A digest that is kept cannot
 * change, so a program names the framing its kept digests were taken with; a new use is best
 * served by `big_endian`, whose length is read with no parser.
 */
export type Framing = 'netstring' | 'little_endian' | 'big_endian';

/** The bytes of a {@link Digest}: SHA-256's 32. */
export const DIGEST_LENGTH = 32;

/** One more than the largest 32-bit word. */
const WORDS = 2 ** 32;

/** `part` with its length before it, as `framing` writes one. */
function framed(framing: Framing, part: Uint8Array): Uint8Array[] {
    if (framing === 'netstring') {
        return [utf8(`${part.length}:`), part, utf8(',')];
    }
    const length = new Uint8Array(8);
    const view = new DataView(length.buffer);
    const little = framing === 'little_endian';
    // A length is below 2^53, so its high word is whole and its low word its remainder.
    view.setUint32(little ? 4 : 0, Math.floor(part.length / WORDS), little);
    view.setUint32(little ? 0 : 4, part.length % WORDS, little);
    return [length, part];
}

/**
 * A digest being taken: the tag, framed as a part is, then each part in the order it was handed
 * over. A program that keeps a digest of several texts cannot hash them one after the other:
 * `['ab', 'c']` and `['a', 'bc']` would be the same bytes. The tag goes first so that a digest of
 * one kind of thing is never taken for another's with the same parts, and no tag runs on into the
 * first part. A text is taken as its bytes of UTF-8. Nothing of the parts is shown.
 *
 * Each part is hashed as it is added, and not kept, so a digest asked for after each of many parts
 * costs what the part does and not what all of them do.
 */
export class Parts {
    readonly #framing: Framing;
    readonly #hash = new Sha256();

    /**
     * A digest under `tag`, which names what is digested and the version of how, such as
     * `app/fingerprint/1`; under none where it is null, as {@link Parts.untagged} is.
     */
    constructor(framing: Framing, tag: string | null) {
        this.#framing = framing;
        if (tag !== null) {
            this.part(tag);
        }
    }

    /**
     * A digest of the parts alone, under no tag: only for a program that keeps digests it took before
     * it named a tag, which cannot change. The list is still framed, but nothing tells such a digest
     * from another kind's of the same parts, so a new use names a tag.
     */
    static untagged(framing: Framing): Parts {
        return new Parts(framing, null);
    }

    /** Adds `part` after those before it, and answers this digest for the next. */
    part(part: string | Uint8Array): this {
        for (const written of framed(this.#framing, typeof part === 'string' ? utf8(part) : part)) {
            this.#hash.update(written);
        }
        return this;
    }

    /** The SHA-256 of the tag and the parts as they were framed; more parts may follow it. */
    digest(): Digest {
        return new Digest(this.#hash.digest());
    }
}

/**
 * A SHA-256, of a tag and its parts as {@link Parts} framed them or of bytes as they are
 * ({@link Digest.of}), written as hex whole or half, and read as a bucket with no modulo bias.
 */
export class Digest {
    readonly #bytes: Bytes;

    /**
     * The SHA-256 of `bytes` as they are, a text as its bytes of UTF-8, with no tag and no framing:
     * the digest of one whole text or file, such as a body a header carries the digest of.
     */
    static of(bytes: string | Uint8Array): Digest {
        return new Digest(sha256(typeof bytes === 'string' ? utf8(bytes) : bytes));
    }

    /** The digest whose 32 bytes are `bytes`, such as one kept as bytes. */
    constructor(bytes: Uint8Array) {
        if (bytes.length !== DIGEST_LENGTH) {
            throw new RangeError(`a digest is 32 bytes, not ${bytes.length}`);
        }
        this.#bytes = Uint8Array.from(bytes);
    }

    /** A copy of the digest's 32 bytes. */
    bytes(): Bytes {
        return Uint8Array.from(this.#bytes);
    }

    /** The digest as 64 lower-case hexadecimal digits. */
    hex(): string {
        return hex(this.#bytes);
    }

    /** Its first 16 bytes as 32 lower-case hexadecimal digits, the first half of {@link hex}. */
    halfHex(): string {
        return hex(this.#bytes.subarray(0, DIGEST_LENGTH / 2));
    }

    toString(): string {
        return this.hex();
    }

    /**
     * The digest read as a number from 0 to `count` - 1 with no bias, as the Rust crate reads it:
     * its eight 32-bit words, most significant byte first, and the first below the largest multiple
     * of `count` within 2^32, by its remainder. Below that multiple every bucket has as many words
     * as every other. Where all eight are past it, the words of the SHA-256 of the digest's bytes
     * are read the same way, and so on; each word is taken with a chance above one half, so the
     * loop ends.
     */
    bucket(count: number): number {
        if (!Number.isInteger(count) || count < 1 || count >= WORDS) {
            throw new RangeError(`a count of buckets is from 1 to 4294967295, not ${count}`);
        }
        const limit = WORDS - (WORDS % count);
        let digest: Uint8Array = this.#bytes;
        for (;;) {
            const view = new DataView(digest.buffer, digest.byteOffset, DIGEST_LENGTH);
            for (let at = 0; at < DIGEST_LENGTH; at += 4) {
                const word = view.getUint32(at);
                if (word < limit) {
                    return word % count;
                }
            }
            digest = sha256(digest);
        }
    }
}

/** What {@link bucket}'s digest is taken under. */
const BUCKET_TAG = 'lunarlight-crypto/bucket/1';

/** What {@link rollout}'s digest is taken under. */
const ROLLOUT_TAG = 'lunarlight-crypto/rollout/1';

/**
 * The bucket of `subject` in `experiment`, from 0 to `count` - 1, `count` from 1 to 2^32 - 1: the
 * same for the same three every time, in every language, and each bucket as likely as every other.
 * The digest is framed `big_endian` under `lunarlight-crypto/bucket/1`. Variants of different
 * weights are buckets of their total weight, each variant the run of buckets its weight is.
 */
export function bucket(experiment: string, subject: string, count: number): number {
    return new Parts('big_endian', BUCKET_TAG)
        .part(experiment)
        .part(subject)
        .digest()
        .bucket(count);
}

/**
 * Whether `subject` is among the `percent` of subjects the rollout `name` reaches: none at 0, every
 * one at 100 and above. A subject that is in at one share is in at every share above it. Its place
 * is read under `lunarlight-crypto/rollout/1`, so a rollout and an experiment that share a name
 * are independent.
 */
export function rollout(name: string, subject: string, percent: number): boolean {
    if (!Number.isInteger(percent) || percent < 0) {
        throw new RangeError(`a share is a whole percent from 0, not ${percent}`);
    }
    return (
        new Parts('big_endian', ROLLOUT_TAG).part(name).part(subject).digest().bucket(100) < percent
    );
}
