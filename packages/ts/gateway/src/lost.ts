// Why a session lost a connection, or did not have one, and waits before it connects again, as the
// Rust crate's `Lost` says it.

import type { Unanswered } from '@nightworksio/lunarlight-http';

/**
 * Why a session lost a connection, or did not have the one it asked for, and waits before it
 * connects again, by the kind it has in every language. A session that only waits says nothing a
 * person can act on, so each wait comes with what led to it. A session is told only that a
 * connection ended, with its close code where it had one, so it says `closed` for a socket that
 * could not be opened or broke off too: the Rust crate's drivers, which open the socket, say which.
 */
export type Lost =
    /** The connection ended, with this close code where it had one. */
    | { readonly kind: 'closed'; readonly code?: number }
    /** The platform did not greet the connection in time. */
    | { readonly kind: 'ungreeted' }
    /** Discord did not acknowledge a beat before the next was due. */
    | { readonly kind: 'unacknowledged' }
    /** The platform asked the session to connect again: Discord's opcode 7, or Slack's `disconnect`. */
    | { readonly kind: 'asked' }
    /** Discord said the session is invalid, its opcode 9. */
    | { readonly kind: 'invalid' }
    /** The request for a Slack connection went unanswered, as `unanswered` says. */
    | { readonly kind: 'unanswered'; readonly unanswered: Unanswered }
    /**
     * Slack answered the request for a connection with no address it could be had at: with this
     * status, and the error code Slack named, where it named one as a short word.
     */
    | { readonly kind: 'unaddressed'; readonly status: number; readonly answered?: string };
