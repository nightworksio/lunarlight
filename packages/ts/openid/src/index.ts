/**
 * An OpenID Connect ID token, or a bearer token of RFC 7519, checked against the rules a caller
 * states: who may issue it, who it is for, when it holds, and what its claims have to say.
 *
 * A sign-in with a provider, a CI run or a service presents one to say who it is, and it proves
 * that and nothing of the request it came with. Its signature is checked before anything it says is
 * believed, so a forged token is never told apart from another by what it claims. The checks are
 * {@link checkIdToken}'s, and {@link screenIdToken} holds a token to what needs no key before keys
 * are fetched for it.
 *
 * What comes out is plain data, and nothing here fetches a key or asks the host for the time: a
 * check reads the time through the `Clock` of `@nightworksio/lunarlight-clock` it is handed. The
 * Rust crate answers the same cases, in `vectors/openid/`.
 *
 * The engine is the Rust crate's, built as the wasm module, wherever {@link useWasm} is given one:
 * the package's own code, on WebCrypto, is for a host that cannot afford the module, and answers
 * the same.
 */

export { FEWEST_RSA_BITS, MOST_TOKEN_BYTES } from './read.ts';
export { type Kind, Refused, type Timing } from './refused.ts';
export {
    ALGORITHMS,
    IdToken,
    type IdTokenCheck,
    type IdTokenScreen,
    LEEWAY,
    type ScreenedIdToken,
} from './rules.ts';
export { VERSION, checkIdToken, requireWasm, screenIdToken, useWasm, whyNot } from './wasm.ts';
export { ModuleRequired } from '@nightworksio/lunarlight-handoff';
