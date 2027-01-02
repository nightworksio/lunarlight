// The one rule a JWT is told by, as the Rust crate `lunarlight-secret` writes it.

/**
 * A JWT, as a pattern JavaScript, PCRE and Rust read alike: what may stand before it, then the
 * token itself as the first group. It is the Rust crate's rule, which `lunarlight-redact` takes as
 * its `jwt` shape, so a token is the same token to every reader.
 *
 * - The header is a JSON object, which every JOSE library writes opening `{"`, so it starts `eyJ`.
 *   It names its algorithm, so it is at least `{"alg":""}`, fourteen characters: `eyJ` and eleven
 *   more, which keeps out a short word that happens to start `eyJ`. A header whose JSON opens with
 *   white space (`eyAi`) is not taken: no JOSE library writes one, and a start widened to every
 *   encoding of `{` would take in words of prose.
 * - A signed token is the header, the payload and the signature. The payload of a JWT is its
 *   claims, a JSON object (RFC 7519, section 7.2), so it starts `eyJ` too; that second anchor keeps
 *   a dotted name after a header out, so no part needs a length of its own. The signature may be
 *   empty: an unsecured JWT still carries the claims somebody presents.
 * - An encrypted token is the header and four parts: the encrypted key, empty where the key is
 *   agreed beforehand (`dir`, ECDH-ES), then the initialization vector, the ciphertext and the tag,
 *   none of them empty. Five parts are what tell one, and it is tried first, so that no two of its
 *   parts are left showing.
 * - What stands before it is the start, a byte base64url does not write, or an escape, `\n`, `\r`,
 *   `\t`, JSON's `\u0022` or a percent-encoded byte: a token logged inside a JSON string or a URL
 *   follows one, and the escape's last characters are base64url's own. The escapes are asked for
 *   first, so the token right after one is the one taken.
 * - A name may be glued to it by `_` or `-`, as a cookie's value or a file's name glues `session-`
 *   or `tok_` to a token: up to three words, each closed by one of the two, from where its run of
 *   base64url begins. The two dots a token needs keep a run of `eyJ` out.
 * - It ends at its last part: a full stop after it is the sentence's.
 *
 * Each place a search may start tries at most four starts of a token, and each reads at most five
 * parts, so the time stays linear in the text, also where JavaScript goes back to try another way.
 */
export const JWT: string = String.raw`(?:^|\\(?:[nrt]|u[0-9A-Fa-f]{4})|%[0-9A-Fa-f]{2}|[^A-Za-z0-9_-])(?:[A-Za-z0-9]*[_-]){0,3}?(eyJ[A-Za-z0-9_-]{11,}\.(?:[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+|eyJ[A-Za-z0-9_-]*\.[A-Za-z0-9_-]*))`;

/**
 * The rule as it is searched for here: a counted class without an end, `{11,}`, takes stack for each
 * character past the count, so a header of millions ran out of it, and the class is repeated behind
 * the count instead. It is the same rule.
 */
const TOKENS = new RegExp(JWT.replace('{11,}', '{11}[A-Za-z0-9_-]*'), 'g');

/** `line` with each JWT in it as `marker`, and what stands before it kept. */
export function withoutJwts(line: string, marker: string): string {
    return line.replaceAll(
        TOKENS,
        (whole: string, token: string) => whole.slice(0, whole.length - token.length) + marker,
    );
}
