/**
 * A cookie session's core, with no store and no cookie, as the Rust crate `lunarlight-session`
 * keeps one: the same ids, the same keys, the same standings and the same decisions of the
 * cross-site check, by the same names.
 *
 * - {@link SessionId} is an opaque id of {@link ID_BYTES} random bytes in base64url, drawn at every
 *   sign-in and every change of the session's rights, which never prints; {@link SessionKey} is the
 *   SHA-256 of an id, written {@link KEY_PREFIX} and 64 lowercase hex digits, which the store keeps
 *   the session under.
 * - {@link Limits} keeps a session {@link IDLE} seconds unused and {@link ABSOLUTE} at all unless the
 *   caller says, and {@link Limits.standing} says whether a session is `live`, to be written as used
 *   again (`touch`), `idle` or `expired`.
 * - {@link CrossSite} checks that a request which changes something was sent by the application's
 *   own pages, by its `Sec-Fetch-Site` and `Origin`, and else by its session's {@link FormToken},
 *   drawn as an id is and apart from it, which {@link FormToken.form} pairs with what the request
 *   carried back as a {@link Form}.
 * - Each refusal is a {@link SessionError} whose kind is the same in every language.
 */

export { type Module, VERSION, requireWasm, useWasm, whyNot } from './wasm.ts';
export { ModuleRequired } from '@nightworksio/lunarlight-handoff';
export { KINDS, type Kind, SessionError, refused, says } from './error.ts';
export { FormToken, ID_BYTES, KEY_PREFIX, SessionId, SessionKey } from './id.ts';
export { ABSOLUTE, IDLE, Limits, type Standing, TOUCH, holds } from './limits.ts';
export { type Carried, CrossSite, Form, SAFE_METHODS, type Sent } from './site.ts';
