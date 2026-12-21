/**
 * Whether `text` is a domain name as a relying party's id is one: a host name by the grammar every
 * package holds one to, with no root's dot, in lower case. A browser writes a page's host in lower
 * case, so an id with a capital matches no ceremony; and a name whose last label is a number, such
 * as `127.0.0.1` or `api.0x7f`, is read by a browser as an address, which no relying party's id is.
 */
export declare function isDomain(text: string): boolean;
/**
 * Whether `text` is an origin as a browser writes one: `https://` and a domain, `http://` and
 * `localhost` or a name under it, each with a port where it is not the scheme's own; and, where
 * `apps` is, an Android app's origin.
 */
export declare function isOrigin(text: string, apps: boolean): boolean;
