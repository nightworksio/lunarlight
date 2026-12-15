// The method, the codes and the bounds of Slack's Socket Mode that a session keeps to, apart from
// the session so that the tests hold them to the Rust crate's without making them its API.

/** The method of Slack's Web API that answers with an address to connect to. */
export const OPEN = 'apps.connections.open';

/**
 * The shortest lifetime of a connection that a session renews before it ends. Slack limits how often
 * a connection may be asked for, and a session that renewed one of a few seconds would ask that
 * often; one that is to last less than this is left for Slack to end.
 */
export const SHORTEST_LIFETIME = 600_000;

/** The reason a disconnect gives where Socket Mode was turned off for the app. */
export const LINK_DISABLED = 'link_disabled';

/**
 * The error codes with which Slack refuses the token itself, or what it is allowed to do: asking
 * again with the same token is refused again.
 */
export const REFUSED: ReadonlySet<string> = new Set([
    'access_denied',
    'account_inactive',
    'ekm_access_denied',
    'invalid_auth',
    'invalid_token',
    'missing_scope',
    'no_permission',
    'not_allowed_token_type',
    'not_authed',
    'token_expired',
    'token_revoked',
]);

/** The most letters of a refusal named the way Slack names one. */
export const MOST_CODE = 64;

/**
 * Whether `word` is named the way Slack names an error, as the Rust crate `lunarlight-slack` reads
 * one: a short word of lowercase letters and underscores, which holds nothing of what was sent.
 */
export function isCode(word: string): boolean {
    return /^[a-z_]+$/.test(word) && word.length <= MOST_CODE;
}
