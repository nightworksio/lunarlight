// The credentials in a header's value that are told from other text, by the headers the http package
// knows for ones that carry a credential.
import { byteLength } from '@nightworksio/lunarlight-shared';
import { credentialsOf } from '@nightworksio/lunarlight-http';

export {
    CREDENTIAL_HEADERS as HEADERS,
    carriesCredential as carries,
    maskedHeader as masked,
} from '@nightworksio/lunarlight-http';

/**
 * How long a credential is, in bytes, that nobody said was a secret, before it is looked for
 * elsewhere. A cookie may say `nl`, and that is in every other word.
 */
export const TELLING = 16;

/** The credentials in the value of the header `name` that are long enough to be told apart. */
export function held(name: string, value: string): string[] {
    return credentialsOf(name, value).filter((piece) => byteLength(piece) >= TELLING);
}
