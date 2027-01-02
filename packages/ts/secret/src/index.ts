/**
 * Secret values that cannot be printed.
 *
 * A token that reaches a log is a token that has to be rotated, and it gets there through a string,
 * a JSON body or an inspection nobody thought about. So a credential is held in a type whose every
 * showing is a marker instead of the value, and whose value leaves only through an explicit
 * `expose`. Every package that carries a credential carries it in one of these types. The Rust
 * crate `lunarlight-secret` holds a secret the same way and shows it with the same marker.
 *
 * - {@link Secret}, one value, and {@link SecretText}, a text with secrets in it, such as a URL or
 *   a header value, which a package takes as a {@link SecretTextLike}. {@link REDACTED} is what
 *   either shows in place of a value, {@link redaction} what a secret of a name shows, and
 *   {@link REDACTED_PREFIX} what each opens with, so a redactor elsewhere writes and finds them
 *   without spelling the marker out. {@link withoutSecrets} takes
 *   known secrets out of a text that was never held in pieces. A secret issued for a time, such as
 *   a token minted for an hour, carries when it expires, which {@link Secret.expiredAt} asks at the
 *   instant the caller's clock tells.
 * - {@link Bound}, the only hosts a secret may be sent to, which {@link Secret.onlyTo} and
 *   {@link Secret.boundTo} bind it to and every value {@link Secret.derived} from it keeps;
 *   {@link Misdirected}, why a request would take a bound secret where it may not go, which names
 *   the secret and the host and never the value; {@link Carried}, what a request keeps of a bound
 *   secret written into its body; {@link Host}, the one reading of a host on a list, with
 *   {@link HostError}; and {@link BoundError}, an entry that is no host.
 * - {@link same}, whether a value presented is one held, and {@link Secret.matches} and
 *   {@link SecretBytes.matches}, whether it is a secret's: in time that follows the length presented
 *   alone, as the Rust crate's `same` compares them.
 * - {@link Secrets}, the port a component asks for a secret by name through, as the Rust crate's
 *   `Secrets` is: an interface alone, which each host writes over what it has.
 * - {@link SecretBytes}, a secret that is bytes, such as a key, as Rust's `Secret<Vec<u8>>` is, and
 *   {@link HoldsSecret}, which a value made from one, such as a key read from it, extends to be
 *   shown as that secret.
 * - {@link isSecret}, the one rule for a setting's name that holds a credential, by the words of
 *   {@link CREDENTIAL_WORDS}, {@link ACCOUNT_WORDS} and {@link WHOLE_WORDS}.
 * - {@link Withholder} and {@link withheld}, which take credentials out of another service's words
 *   before an operator is shown them, as the Rust crate's `withheld` module does, and {@link JWT},
 *   the one rule a JWT is told by, which the redact package takes as its shape too.
 * - {@link keyPattern}, the pattern a vendor's keys are written in, by the prefixes a path is read
 *   by: the redact package takes the vendor's keys out of a text by it.
 * - {@link withheldSaid}, what a message says kept for another language, a credential in its arguments
 *   withheld as it is from its English.
 * - {@link inspectedAs} and {@link inspectedAsRedacted}, how Node's inspector shows a type of any
 *   package that holds what may be a credential: by its name and a view of it, or as a redaction.
 */

export {
    Bound,
    BoundError,
    Carried,
    Host,
    HostError,
    type HostFault,
    Misdirected,
    type MisdirectedKind,
    hostNameMessage,
} from './bound.ts';
export { HoldsSecret, SecretBytes } from './bytes.ts';
export { JWT } from './jwt.ts';
export { ESCAPED, type KeyPrefix, keyPattern } from './key.ts';
export { login } from './login.ts';
export {
    ACCOUNT_WORDS,
    CREDENTIAL_ENDINGS,
    CREDENTIAL_LAST_WORDS,
    CREDENTIAL_WORDS,
    WHOLE_WORDS,
    isAKeyName,
    isSecret,
    namesAKey,
    plainName,
} from './names.ts';
export {
    REDACTED,
    REDACTED_PREFIX,
    STAND_IN,
    Secret,
    inspectedAs,
    inspectedAsRedacted,
    redaction,
    same,
} from './secret.ts';
export type { Secrets } from './secrets.ts';
export { type Segment, SecretText, type SecretTextLike, withoutSecrets } from './text.ts';
export {
    Withholder,
    excerpt,
    pathWithoutCredentials,
    withheld,
    withheldBy,
    withheldText,
    withoutCredentials,
    withoutQuery,
} from './withheld.ts';
export { withheldSaid, withheldTold } from './withheld-said.ts';
