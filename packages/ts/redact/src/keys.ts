// Keys whose value is removed whatever it looks like.

import { lower, utf8 } from '@nightworksio/lunarlight-bytes';
import { ACCOUNT_WORDS, CREDENTIAL_WORDS, WHOLE_WORDS } from '@nightworksio/lunarlight-secret';

/** Keys whose value is a credential. */
export const CREDENTIALS: readonly string[] = [
    'authorization',
    'proxy_authorization',
    'cookie',
    'set_cookie',
    'x_api_key',
    'api_key',
    'x_auth_token',
    'auth_token',
    'bearer_token',
    'token',
    'access_token',
    'refresh_token',
    'id_token',
    'session_token',
    'password',
    'passwd',
    'passphrase',
    'secret',
    'client_secret',
    'webhook_secret',
    'signing_secret',
    'private_key',
    'secret_key',
    'signing_key',
    'access_key',
    'secret_access_key',
    'http_authorization',
    'http_cookie',
    'kek',
    'dek',
    'wrapped_kek',
    'wrapped_dek',
    'master_kek',
    'account_key',
    'pwd',
    'pass',
    'x_amz_signature',
    'x_goog_signature',
];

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
    '_private_key',
    '_secret_key',
    '_signing_key',
];

/**
 * The same, where the ending must be a word of its own: `DB_PASS` and `dbPass`, and neither
 * `bypass` nor `compass`.
 */
export const CREDENTIAL_LAST_WORDS: readonly string[] = ['_pass'];

/** What says how something went, and is no password. */
export const RESULTS: readonly string[] = [
    'true',
    'false',
    'null',
    'ok',
    'yes',
    'no',
    'done',
    'passed',
    'failed',
    'skipped',
];

/** Units a count is written with. */
export const UNITS: readonly string[] = ['%', 'ns', 'us', 'ms', 's', 'm', 'h', 'Hz', 'kHz'];

/**
 * Accounts and services that have a password, as the end of what is before `pass`. None of them
 * ends a word that is something else before it, as `com` does in `compass`.
 */
export const ACCOUNTS: readonly string[] = [
    'db',
    'database',
    'sql',
    'postgres',
    'pg',
    'mongo',
    'redis',
    'rabbitmq',
    'amqp',
    'smtp',
    'imap',
    'mail',
    'ftp',
    'ssh',
    'user',
    'username',
    'admin',
    'root',
    'api',
    'http',
    'https',
    'proxy',
    'ldap',
    'vpn',
    'wifi',
    'login',
    'account',
    'server',
    'auth',
    'keystore',
];

/** Keys whose value is private content rather than a credential. */
export const PRIVATE_CONTENT: readonly string[] = [
    'filename',
    'original_filename',
    'source_filename',
];

/**
 * The keys whose value is removed whatever it contains, in JSON and in text.
 *
 * A key is compared without regard to case or to `_`, `-` and spaces, so `client_secret`,
 * `Client-Secret` and `clientSecret` are one entry.
 */
export interface Keys {
    /**
     * Sets that ship:
     *
     * - `credentials`: `authorization`, `cookie`, `password`, `access_token` and their kind, and
     *   every key that ends as one of them does: `DB_PASSWORD`, `stripe_secret_key`.
     * - `private_content`: what is private and no credential. An uploaded document's name is in
     *   it because a bank names a statement for the account it covers.
     * - `settings`: the keys of an application's configuration, read by the words in them:
     *   `mail.password`, `APP_KEY`, `SESSION_ID`, `qbt_sid`. The words are the secret package's,
     *   which its `isSecret` reads a settings line by, so a setting is withheld there exactly where
     *   it is redacted here: the words of a credential and of the account it belongs to anywhere in
     *   the key, and `sid` as a word of its own. Each entry is named in lower case. Too broad for a
     *   log, where `token_count` is one of them.
     */
    readonly sets?: readonly KeySet[] | undefined;
    /** Whole keys. */
    readonly named?: readonly string[] | undefined;
    /** What a key has anywhere in it. */
    readonly holding?: readonly string[] | undefined;
    /** What a key ends with: an ending and not a word, so that `kind` is no `key`. */
    readonly ending?: readonly string[] | undefined;
}

export type KeySet = 'credentials' | 'private_content' | 'settings';

/** How an entry is compared with a key. */
/**
 * How an entry is compared with a key. A `setting` is a word of the settings anywhere in a key and
 * a `setting word` one as a word of its own, and what is under either goes whatever it says.
 */
type How = 'named' | 'holding' | 'ending' | 'last word' | 'setting' | 'setting word';

/** An entry: as it is compared, and as it was written, which is what a report calls it. */
export interface Entry {
    readonly how: How;
    readonly plain: string;
    readonly written: string;
}

const entries = (how: How, written: readonly string[] = []): Entry[] =>
    written
        .map((written) => ({ how, plain: plain(written), written }))
        // A blank entry would be held by every key there is.
        .filter((entry) => entry.plain !== '');

const SETS: Readonly<Record<KeySet, readonly Entry[]>> = {
    credentials: [
        ...entries('named', CREDENTIALS),
        ...entries('ending', CREDENTIAL_ENDINGS),
        ...entries('last word', CREDENTIAL_LAST_WORDS),
    ],
    private_content: entries('named', PRIVATE_CONTENT),
    settings: [
        ...entries('setting', [...CREDENTIAL_WORDS, ...ACCOUNT_WORDS].map(lower)),
        ...entries('setting word', WHOLE_WORDS.map(lower)),
    ],
};

export function listed({ sets = [], named, holding, ending }: Keys): Entry[] {
    return [
        ...sets.flatMap((set) => SETS[set]),
        ...entries('named', named),
        ...entries('holding', holding),
        ...entries('ending', ending),
    ];
}

/** Which of `keys` is `key`, the first where it is several, or -1. */
export function position(keys: readonly Entry[], key: string): number {
    const compared = plain(key);
    return keys.findIndex((entry) => holds(entry, key, compared));
}

/**
 * Whether one of the settings among `keys` holds `key`, whichever entry is first: its value then
 * goes whatever it says, as the withholder takes it.
 */
export function isSetting(keys: readonly Entry[], key: string): boolean {
    const compared = plain(key);
    return keys.some(
        (entry) =>
            (entry.how === 'setting' || entry.how === 'setting word') &&
            holds(entry, key, compared),
    );
}

/** Whether `entry` holds `key`, which is `compared` as a key is compared. */
function holds({ how, plain }: Entry, key: string, compared: string): boolean {
    switch (how) {
        case 'named':
            return compared === plain;
        case 'holding':
        case 'setting':
            return compared.includes(plain);
        case 'ending':
            return compared.endsWith(plain);
        case 'last word':
            return compared.endsWith(plain) && (hasLastWord(key, plain) || isAccount(key));
        case 'setting word':
            return lower(key)
                .split(/[^a-z0-9]/)
                .includes(plain);
    }
}

/**
 * Whether `value`, all of it, is no credential under a key that has another meaning: `PWD` is
 * also where a shell is, and `pass` how many tests did.
 */
export function meansOtherwise(key: string, value: string): boolean {
    const name = lower(key);
    return name.endsWith('pass')
        ? !isAccount(name) && isResult(trimmed(value))
        : name.endsWith('pwd') && isDirectory(value);
}

/**
 * Whether `number` is no credential under `key`: a count under a key that ends with `pass`, as a
 * text that is one would be. A number is judged by its value, because how it is written differs
 * between languages: `1e16` is `10000000000000000` to one and `1e16` to another. A count is never
 * below zero.
 */
export function isCount(key: string, number: number): boolean {
    const name = lower(key);
    return name.endsWith('pass') && !isAccount(name) && number >= 0;
}

/**
 * Whether `key` is the `pass` of an account or a service: `DB_PASS`, `smtppass`. What is under it
 * is a password, whatever it looks like.
 */
export function isAccount(key: string): boolean {
    const name = lower(key);
    const before = name.slice(0, -'pass'.length).replace(/-?_?$/, '');
    return name.endsWith('pass') && ACCOUNTS.some((account) => before.endsWith(account));
}

/**
 * Whether `value` says how something went: a word for it, or a count, such as `12`, `0.5`, `98%`,
 * `12ms`, `12/12` and `12 of 12`.
 */
function isResult(value: string): boolean {
    const separator = value.includes(' of ') ? ' of ' : '/';
    const at = value.indexOf(separator);
    const [part, whole] =
        at === -1 ? [value, '0'] : [value.slice(0, at), value.slice(at + separator.length)];
    return RESULTS.includes(lower(value)) || (isAmount(part) && isAmount(whole));
}

/** Whether `text` is a number, with or without a unit. */
function isAmount(text: string): boolean {
    // A unit has neither a digit nor a point, so what is said of the number is said of all of it.
    const unit = text.replace(/^[0-9.]+/, '');
    return (
        /\d/.test(text) &&
        text.indexOf('.') === text.lastIndexOf('.') &&
        (unit === '' || UNITS.includes(unit))
    );
}

/**
 * Whether `value` is a path. A password may begin with a slash as well, and is told by the rest:
 * one name that mixes digits or capitals into its letters, or a sign that Base64 has and a path
 * has not.
 */
function isDirectory(value: string): boolean {
    const name = value.slice(1);
    const random =
        !name.includes('/') && utf8(name).length >= 8 && /\d/.test(name) && /[A-Za-z]/.test(name);
    return (
        /^[\0-\x7f]:\\/.test(value) ||
        /^(?:~|\.\.?)(?:\/|$)/.test(value) ||
        (value.startsWith('/') && !random && !/[+=]/.test(value))
    );
}

/**
 * Whether the last word of `key` is as long as `word`, which it ends with: after something that
 * is no letter, or as a capital after a small one.
 */
function hasLastWord(key: string, word: string): boolean {
    const start = key.length - word.length;
    // The character before the word and its first. Where nothing is before it, the slice starts
    // past where it ends and is empty.
    return /[^A-Za-z]|[a-z][A-Z]/.test(key.slice(start - 1, start + 1));
}

/** `key` as it is compared: in lower case, without what separates its words. */
function plain(key: string): string {
    return lower(key.replace(/[_\- ]/g, ''));
}

/** `text` without the white space around it, as Unicode and not as JavaScript counts it. */
function trimmed(text: string): string {
    let end = text.length;
    while (/\p{White_Space}/u.test(text.charAt(end - 1))) {
        end--;
    }
    return text.slice(0, end).replace(/^\p{White_Space}+/u, '');
}
