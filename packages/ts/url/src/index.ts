/**
 * A URL read as the WHATWG URL Standard reads one, as the Rust crate `lunarlight-url` reads it,
 * state for state: parsed on its own or joined against a base, its host a domain read through UTS
 * #46 by `idna`, an IPv4 or an IPv6 address, an opaque host or the empty host, each part sliced by
 * position, its origin, and its login shown by nothing but a method whose name starts with
 * `expose`. A refused text is a `UrlError` of the crate's kinds.
 */

export { KINDS, type Kind, UrlError } from './error.ts';
export { type Host, type HostKind, parseHost, parseOpaqueHost } from './host.ts';
export { Origin, type OriginTuple } from './origin.ts';
export { defaultPort, isSpecial } from './parse.ts';
export { MOST_URL_BYTES, SPECIAL_SCHEMES } from './tables.ts';
export { type Position, POSITIONS, Url, Userinfo } from './url.ts';
