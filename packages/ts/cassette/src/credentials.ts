// The credentials in a header's value that are told from other text, by the rule the http package
// withholds a header's value by.
import { byteLength, sameAscii } from '@nightworksio/lunarlight-shared';
import { credentialsOf, withholdsHeader } from '@nightworksio/lunarlight-http';

export {
    CREDENTIAL_HEADERS as HEADERS,
    maskedHeader as masked,
    withholdsHeader as withholds,
} from '@nightworksio/lunarlight-http';

/**
 * Whether the header `name` of an exchange carries a credential: what shows it withholds its value,
 * by its name, and it is none of `shown`, the headers a test keeps as they are. `X-Csrf-Token` and
 * `X-Hub-Signature` carry one as `Authorization` does.
 */
export function carries(name: string, shown: readonly string[]): boolean {
    return withholdsHeader(name) && !shown.some((one) => sameAscii(one, name));
}

/**
 * How long a credential is, in bytes, that nobody said was a secret, before it is looked for
 * elsewhere. A cookie may say `nl`, and that is in every other word.
 */
export const TELLING = 16;

/** The credentials in the value of the header `name` that are long enough to be told apart. */
export function held(name: string, value: string): string[] {
    return credentialsOf(name, value).filter((piece) => byteLength(piece) >= TELLING);
}
