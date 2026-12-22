/**
 * The words that name a credential itself: a setting called by one is secret, and a path segment
 * after one is the credential it names.
 */
export declare const CREDENTIAL_WORDS: readonly string[];
/**
 * The words that name the account or the sign-in a credential belongs to: a setting called by one
 * is secret too. A path segment after one is not withheld, because a path names accounts and
 * sign-ins by their routes.
 */
export declare const ACCOUNT_WORDS: readonly string[];
/**
 * Names that are a credential only as a whole word, being too short to look for inside a longer
 * one: a session cookie is called `SID`, and `INSIDE` is not one; PHP calls its own `PHPSESSID`,
 * which holds no word of the lists above. A word of a name is what stands between characters that
 * are no ASCII letter or digit.
 */
export declare const WHOLE_WORDS: readonly string[];
/**
 * `name` as a setting's name or a key is compared: in lower case, without the `_`, `-` and spaces
 * that part its words, so `TO_KEN`, `to-ken` and `token` are one name. {@link isSecret} and the
 * redact package both read a name through it, so a name is withheld exactly where it is redacted.
 */
export declare function plainName(name: string): string;
/**
 * Whether a setting's value must be withheld when configuration is displayed: its name holds one of
 * {@link CREDENTIAL_WORDS} or {@link ACCOUNT_WORDS} anywhere, read without its `_`, `-` and spaces as
 * the redact package reads a key, or one of {@link WHOLE_WORDS} as a word of its own, without regard
 * to ASCII case.
 */
export declare function isSecret(name: string): boolean;
