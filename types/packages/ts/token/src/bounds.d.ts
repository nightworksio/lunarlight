/**
 * What the first part of a token of any version starts with, before the version's digits: letters
 * no word starts with, so a secret scanner that meets them knows a token is there.
 */
export declare const VERSION_PREFIX = "llt";
/**
 * The first part of a token of this form, `VERSION_PREFIX` and the version: the form's, not the
 * package's, which is why it is not named `VERSION`.
 */
export declare const TOKEN_VERSION = "llt1";
/**
 * What a token's signature is made over before the token up to its last `.`: a signature made with
 * the same key for another protocol does not pass for a token's.
 */
export declare const LABEL = "lunarlight-token\n";
/**
 * The most bytes a token is read from. The longest a token of this form can be is 440, with an
 * Ed25519 signature and the longest subject.
 */
export declare const MOST_TOKEN_BYTES = 512;
/** The most bytes of a key id or a purpose. */
export declare const MOST_NAME_BYTES = 64;
/** The most bytes of a subject. It travels in an address, so it is kept small: an id, not a record. */
export declare const MOST_SUBJECT_BYTES = 128;
/** The random bytes of a token's nonce: 128 bits, so no two tokens are alike and a kept hash cannot be guessed back. */
export declare const NONCE_BYTES = 16;
/** The bytes of an HMAC-SHA-256 signature. */
export declare const HMAC_BYTES = 32;
/** The bytes of an Ed25519 signature. */
export declare const ED25519_BYTES = 64;
/**
 * The longest a token lasts, in seconds: 400 days, past the thirteen months a consent is asked
 * again after, and short enough that a token is not a password.
 */
export declare const MOST_LIFE = 34560000;
/**
 * The latest second a token is issued or expires at: the most eleven digits write, in the year
 * 5138, so every language holds it exactly, a `Date` among them.
 */
export declare const MOST_SECOND = 99999999999;
/** The fewest bytes of a shared key: 256 bits, as many as the HMAC's hash has. */
export declare const FEWEST_KEY_BYTES = 32;
/** The leeway a token is read with where the caller names none, in seconds: a minute. */
export declare const LEEWAY = 60;
/** The random bytes of a token made by `Token.random`: 256 bits, in 43 characters of base64url. */
export declare const RANDOM_BYTES = 32;
/** What a kept hash starts with: the name of the hash, so another can follow it. */
export declare const HASH_PREFIX = "sha256:";
/** The fewest digits a one-time code has. */
export declare const FEWEST_DIGITS = 6;
/** The most digits a one-time code has: every one of them is drawn from eight random bytes. */
export declare const MOST_DIGITS = 10;
