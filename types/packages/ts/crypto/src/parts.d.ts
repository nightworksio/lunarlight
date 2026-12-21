import { type Bytes } from '../../bytes/src/index.ts';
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
export declare const DIGEST_LENGTH = 32;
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
export declare class Parts {
    #private;
    /**
     * A digest under `tag`, which names what is digested and the version of how, such as
     * `app/fingerprint/1`; under none where it is null, as {@link Parts.untagged} is.
     */
    constructor(framing: Framing, tag: string | null);
    /**
     * A digest of the parts alone, under no tag: only for a program that keeps digests it took before
     * it named a tag, which cannot change. The list is still framed, but nothing tells such a digest
     * from another kind's of the same parts, so a new use names a tag.
     */
    static untagged(framing: Framing): Parts;
    /** Adds `part` after those before it, and answers this digest for the next. */
    part(part: string | Uint8Array): this;
    /** The SHA-256 of the tag and the parts as they were framed; more parts may follow it. */
    digest(): Digest;
}
/**
 * A SHA-256, of a tag and its parts as {@link Parts} framed them or of bytes as they are
 * ({@link Digest.of}), written as hex whole or half, and read as a bucket with no modulo bias.
 */
export declare class Digest {
    #private;
    /**
     * The SHA-256 of `bytes` as they are, a text as its bytes of UTF-8, with no tag and no framing:
     * the digest of one whole text or file, such as a body a header carries the digest of.
     */
    static of(bytes: string | Uint8Array): Digest;
    /** The digest whose 32 bytes are `bytes`, such as one kept as bytes. */
    constructor(bytes: Uint8Array);
    /** A copy of the digest's 32 bytes. */
    bytes(): Bytes;
    /** The digest as 64 lower-case hexadecimal digits. */
    hex(): string;
    /** Its first 16 bytes as 32 lower-case hexadecimal digits, the first half of {@link hex}. */
    halfHex(): string;
    toString(): string;
    /**
     * The digest read as a number from 0 to `count` - 1 with no bias, as the Rust crate reads it:
     * its eight 32-bit words, most significant byte first, and the first below the largest multiple
     * of `count` within 2^32, by its remainder. Below that multiple every bucket has as many words
     * as every other. Where all eight are past it, the words of the SHA-256 of the digest's bytes
     * are read the same way, and so on; each word is taken with a chance above one half, so the
     * loop ends.
     */
    bucket(count: number): number;
}
/**
 * The bucket of `subject` in `experiment`, from 0 to `count` - 1, `count` from 1 to 2^32 - 1: the
 * same for the same three every time, in every language, and each bucket as likely as every other.
 * The digest is framed `big_endian` under `lunarlight-crypto/bucket/1`. Variants of different
 * weights are buckets of their total weight, each variant the run of buckets its weight is.
 */
export declare function bucket(experiment: string, subject: string, count: number): number;
/**
 * Whether `subject` is among the `percent` of subjects the rollout `name` reaches: none at 0, every
 * one at 100 and above. A subject that is in at one share is in at every share above it. Its place
 * is read under `lunarlight-crypto/rollout/1`, so a rollout and an experiment that share a name
 * are independent.
 */
export declare function rollout(name: string, subject: string, percent: number): boolean;
