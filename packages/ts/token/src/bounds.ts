// The bounds of a token's form and of what reads it, the same in every language.

/**
 * What a token's `typ` ends in, after its purpose: `invite+jwt`. Each purpose has a type of its own
 * (RFC 8725, section 3.11), so a token of one passes for none of another, nor for any other JWT the
 * same key signs.
 */
export const TYPE_SUFFIX = '+jwt';

/**
 * The purposes no token is for: before {@link TYPE_SUFFIX} each names the type a standard gives a
 * JWT of its own, as IANA registers them among the media types that end in `+jwt`.
 *
 * A token for one of them would be a real one of that type to whoever takes the key it is signed
 * with: an access token of RFC 9068, for `at`, or a logout token, for `logout`. A type is read in
 * either case (RFC 7515, section 4.1.9), and so is a purpose held to these. A registered type with
 * a `.` in it is not here, as no purpose holds one.
 */
export const STANDARD_TYPES: readonly string[] = [
    'at',
    'client-authentication',
    'dpop',
    'eat',
    'entity-statement',
    'explicit-registration-response',
    'jwk-set',
    'kb',
    'logout',
    'oauth-authz-req',
    'provided-claims',
    'resolve-response',
    'secevent',
    'statuslist',
    'token-introspection',
    'trust-mark',
    'trust-mark-delegation',
    'trust-mark-status-response',
    'vc',
    'vp',
];

/**
 * The most bytes a token is read from, asked before anything of it is decoded. The longest a token
 * written here can be is 3507, with every text it carries as long as it may be and escaped to six
 * times that.
 */
export const MOST_TOKEN_BYTES = 4096;

/** The most bytes of a key id or a purpose. */
export const MOST_NAME_BYTES = 64;

/**
 * The most bytes of a subject, and of an issuer, an audience and a token's own id. Each travels in
 * an address, so it is kept small: an id, not a record.
 */
export const MOST_SUBJECT_BYTES = 128;

/** The random bytes of a token's id, its `jti`: 128 bits, so no two tokens are alike and a kept hash cannot be guessed back. */
export const JTI_BYTES = 16;

/** The bytes of an HMAC-SHA-256 signature. */
export const HMAC_BYTES = 32;

/** The bytes of an Ed25519 signature. */
export const ED25519_BYTES = 64;

/**
 * The longest a token lasts, in seconds: 400 days, past the thirteen months a consent is asked
 * again after, and short enough that a token is not a password.
 */
export const MOST_LIFE = 34_560_000;

/**
 * The latest second a token is issued or expires at: the most eleven digits write, in the year
 * 5138, so every language holds it exactly, a `Date` among them.
 */
export const MOST_SECOND = 99_999_999_999;

/** The fewest bytes of a shared key: 256 bits, as many as the HMAC's hash has. */
export const FEWEST_KEY_BYTES = 32;

/** The leeway a token is read with where the caller names none, in seconds: a minute. */
export const LEEWAY = 60;

/** The random bytes of a token made by `Token.random`: 256 bits, in 43 characters of base64url. */
export const RANDOM_BYTES = 32;

/** What a kept hash starts with: the name of the hash, so another can follow it. */
export const HASH_PREFIX = 'sha256:';

/** The fewest digits a one-time code has. */
export const FEWEST_DIGITS = 6;

/** The most digits a one-time code has: every one of them is drawn from eight random bytes. */
export const MOST_DIGITS = 10;

/** The seconds of a step: a code changes every half minute, as every authenticator app counts. */
export const TOTP_STEP = 30;

/**
 * The steps either side of now whose code also holds: a clock a little off, or a code typed as it
 * changed, still holds, and a code holds for at most a minute and a half.
 */
export const TOTP_WINDOW = 1;

/** The digits of a code unless the caller asks for more: what every authenticator app shows. */
export const TOTP_DIGITS = 6;

/** The most digits a TOTP code has: RFC 6238 prints its codes in eight. */
export const MOST_TOTP_DIGITS = 8;

/** The bytes of a drawn secret: 160 bits, as RFC 4226 recommends. */
export const TOTP_SECRET_BYTES = 20;

/** The fewest bytes of a secret: RFC 4226 asks for 128 bits at least. */
export const TOTP_FEWEST_SECRET_BYTES = 16;

/** The most bytes of a secret: an HMAC-SHA-1 key's block, past which a key is only hashed first. */
export const MOST_TOTP_SECRET_BYTES = 64;

/**
 * The last step a code is worked out at or taken after: 2^53 − 1, the largest whole number every
 * language holds exactly, so a step one twin writes is the step another reads.
 */
export const MOST_TOTP_STEP = 9_007_199_254_740_991;
