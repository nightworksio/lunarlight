import type { Settings } from './settings.ts';
/** The client data's `type` of a registration. */
export declare const CREATE = "webauthn.create";
/** The client data's `type` of an authentication. */
export declare const GET = "webauthn.get";
/**
 * Checks the client data `bytes` of a ceremony of `type` whose challenge was `challenge`, as Web
 * Authentication's sections 7.1 and 7.2 have a relying party check it: a JSON object whose `type`,
 * `challenge` and `origin` are text, with a truth value for `crossOrigin` and a text for
 * `topOrigin` where they are written; then the type, the challenge, the origin, and the frame the
 * ceremony ran in, in that order. Any other member is passed over, as a browser may add one.
 */
export declare function checkClientData(settings: Settings, bytes: Uint8Array, type: string, challenge: Uint8Array): void;
