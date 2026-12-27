// The one rule for a setting's name that holds a credential, which the withholder reads a settings
// line by and the redact package reads an application's settings by.

import { lower, upper } from '@nightworksio/lunarlight-bytes';

/**
 * The words that name a credential itself: a setting called by one is secret, and a path segment
 * after one is the credential it names.
 */
export const CREDENTIAL_WORDS: readonly string[] = [
    'KEY',
    'PASS',
    'SECRET',
    'TOKEN',
    'PRIVATE',
    'CREDENTIAL',
    'BEARER',
];

/**
 * The words that name the account or the sign-in a credential belongs to: a setting called by one
 * is secret too. A path segment after one is not withheld, because a path names accounts and
 * sign-ins by their routes.
 */
export const ACCOUNT_WORDS: readonly string[] = ['AUTH', 'USER', 'SESSION', 'COOKIE'];

/**
 * What the name of a credential ends with, whatever it is for: `DB_PASSWORD`, `githubToken`,
 * `PGPASSWORD`. An ending and not a word within, so that `max_tokens`, `csrf_token_name` and
 * `API_KEY_FILE` are none.
 */
export const CREDENTIAL_ENDINGS: readonly string[] = [
    '_password',
    '_passwd',
    '_pwd',
    '_wachtwoord',
    '_passphrase',
    '_secret',
    '_token',
    '_api_key',
    '_access_key',
    '_auth_key',
    '_private_key',
    '_secret_key',
    '_signing_key',
];

/**
 * The same, where the ending must be a word of its own: `DB_PASS` and `dbPass`, and neither
 * `bypass` nor `compass`.
 */
export const CREDENTIAL_LAST_WORDS: readonly string[] = ['_pass'];

/**
 * Names that are a credential only as a whole word, being too short to look for inside a longer
 * one: a session cookie is called `SID`, and `INSIDE` is not one; PHP calls its own `PHPSESSID`,
 * which holds no word of the lists above. A word of a name is what stands between characters that
 * are no ASCII letter or digit.
 */
export const WHOLE_WORDS: readonly string[] = ['SID', 'PHPSESSID'];

/**
 * `name` as a setting's name or a key is compared: in lower case, without the `_`, `-` and spaces
 * that part its words, so `TO_KEN`, `to-ken` and `token` are one name. {@link isSecret} and the
 * redact package both read a name through it, so a name is withheld exactly where it is redacted.
 */
export function plainName(name: string): string {
    return lower(name.replace(/[_\- ]/g, ''));
}

/**
 * Whether a setting's value must be withheld when configuration is displayed: its name holds one of
 * {@link CREDENTIAL_WORDS} or {@link ACCOUNT_WORDS} anywhere, read without its `_`, `-` and spaces as
 * the redact package reads a key, or one of {@link WHOLE_WORDS} as a word of its own, without regard
 * to ASCII case.
 */
export function isSecret(name: string): boolean {
    const raised = upper(name);
    // Read without what separates its words, as the redact package reads a key.
    const joined = plainName(name);
    return (
        [...CREDENTIAL_WORDS, ...ACCOUNT_WORDS].some((word) => joined.includes(lower(word))) ||
        raised.split(/[^A-Z0-9]/).some((word) => WHOLE_WORDS.includes(word))
    );
}

/**
 * Words that name a credential where a path segment holds one whole, beside the credential words and
 * what the name of a credential ends with.
 */
export const SEGMENT_WORDS: readonly string[] = ['PASSCODE', 'PASSKEY'];

/**
 * The names of a credential, whole: after a path's segment that names a credential, what is one of
 * these is a name too, and anything else is the credential, though it ends in such a word.
 */
export const KEY_NAMES: readonly string[] = [
    'access_key',
    'access_token',
    'api_key',
    'api_token',
    'auth_key',
    'auth_token',
    'bearer',
    'bearer_token',
    'client_key',
    'client_secret',
    'credential',
    'csrf_token',
    'device_token',
    'id_token',
    'key',
    'pass',
    'passcode',
    'passkey',
    'passphrase',
    'passwd',
    'password',
    'personal_access_token',
    'private',
    'private_key',
    'pwd',
    'refresh_token',
    'secret',
    'secret_key',
    'session_token',
    'signing_key',
    'token',
    'wachtwoord',
    'webhook_secret',
];

/**
 * The path segments after which forty hexadecimal digits are a commit's hash. Anywhere else they are
 * as likely a token, which several code hosts write so.
 */
export const COMMIT_WORDS: readonly string[] = [
    'archive',
    'blame',
    'blob',
    'blobs',
    'commit',
    'commits',
    'compare',
    'diff',
    'patch',
    'raw',
    'rev',
    'revision',
    'revisions',
    'statuses',
    'tree',
    'trees',
];

/** The lists as they are compared, each spelled once. */
const PLAIN_NAMES: ReadonlySet<string> = new Set(KEY_NAMES.map(plainName));
const CREDENTIALS: ReadonlySet<string> = new Set([...CREDENTIAL_WORDS, ...SEGMENT_WORDS]);
const ENDINGS: readonly string[] = CREDENTIAL_ENDINGS.map((ending) => upper(plainName(ending)));

/**
 * Whether a path segment names a credential, so the segment after it is that credential: one of its
 * words does, whole. `/keys/` and `/accessTokens/` do, while `/keyboard/` and `/monkey/` only hold
 * the letters. A word is written in one case or with a capital first, and stands between digits,
 * separators and changes of case; a letter outside ASCII is part of one, and has no case here.
 */
export function namesAKey(segment: string): boolean {
    return segmentWords(segment).some((word) => {
        const raised = upper(word);
        return isCredential(raised) || isCredential(raised.replace(/S$/, ''));
    });
}

/**
 * Whether `text` is, whole, the name of a credential, `access_token` or `API-Keys`, and not a text
 * that holds such a word or ends in one: after a name, `my-secret-9f2` and `hunter2token` are the
 * credential the name announced. A route's placeholder, `{key}`, is a name too.
 */
export function isAKeyName(text: string): boolean {
    const name = plainName(text.replace(/^\{([^]*)\}$/, '$1'));
    return PLAIN_NAMES.has(name) || PLAIN_NAMES.has(name.replace(/s$/, ''));
}

/** Whether forty hexadecimal digits after `segment` are a commit's hash. */
export function namesACommit(segment: string): boolean {
    return COMMIT_WORDS.includes(lower(segment));
}

/** The words of a path segment, each written in one case or with a capital first. */
export function segmentWords(segment: string): readonly string[] {
    const runs = segment.match(/[A-Z]+[a-z\u0080-\uffff]*|[a-z\u0080-\uffff]+/g) ?? [];
    return runs.flatMap((run) => {
        // Of several capitals in front of small letters, the last one opens the next word.
        const opens = run.search(/[a-z\u0080-\uffff]/) - 1;
        return opens > 0 ? [run.slice(0, opens), run.slice(opens)] : [run];
    });
}

/** Whether `word`, in capitals, is a credential's name or ends with one. */
function isCredential(word: string): boolean {
    return CREDENTIALS.has(word) || ENDINGS.some((ending) => word.endsWith(ending));
}
