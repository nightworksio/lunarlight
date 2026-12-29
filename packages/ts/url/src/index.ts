/**
 * A URL read as the WHATWG URL Standard reads one, as the Rust crate `lunarlight-url` reads it:
 * parsed on its own or joined against a base, its parts told apart where the platform's `URL`
 * runs them together (a query or a fragment that is empty and one that is absent, a host that is
 * empty and none), and its login shown by nothing but a method whose name starts with `expose`.
 *
 * It reads through the platform's own `URL`, which reads by the same standard, so it carries no
 * parser and no tables of its own.
 */

export { MOST_URL_BYTES, SPECIAL_SCHEMES } from './tables.ts';
export {
    type Host,
    type HostKind,
    Url,
    UrlError,
    type UrlErrorKind,
    Userinfo,
    defaultPort,
    isSpecial,
} from './url.ts';
