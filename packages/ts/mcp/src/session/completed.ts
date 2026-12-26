// How a result is written: what it holds and, from `2026-07-28` on, that it is whole, who the server
// is, and how long it may be kept.

import { NewValue } from '@nightworksio/lunarlight-json';

import { SERVER_INFO } from '../method.ts';
import { type Revision, stateless } from '../revision.ts';
import type { Server } from '../server.ts';
import { type Members, titled } from '../written.ts';

/**
 * How long a client may keep a result, which it is told from `2026-07-28` on: `unsaid`, where it
 * answers one call and no other; `once`, where it is the client's own and stale at once, as what a
 * resource holds is, which the application alone knows the life of; and `listed`, as the server
 * says of its lists.
 */
export type Kept = 'unsaid' | 'once' | 'listed';

/** Who `server` is, as `revision` writes it. */
export function who(server: Server, revision: Revision): NewValue {
    const info = server.info();
    return NewValue.object([
        ['name', NewValue.string(info.name)],
        ...titled(revision, info.title),
        ['version', NewValue.string(info.version)],
    ]);
}

/** The result `members`, as `revision` writes one that may be `kept` so long. */
export function completed(
    server: Server,
    revision: Revision,
    kept: Kept,
    members: Members,
): string {
    if (!stateless(revision)) {
        return NewValue.object(members).compact();
    }
    const listed = kept === 'listed';
    const lasting: Members =
        kept === 'unsaid'
            ? []
            : [
                  ['ttlMs', NewValue.number(String(listed ? server.fresh() : 0))],
                  [
                      'cacheScope',
                      NewValue.string(listed && server.isShared() ? 'public' : 'private'),
                  ],
              ];
    return NewValue.object([
        ['resultType', NewValue.string('complete')],
        ...members,
        ...lasting,
        ['_meta', NewValue.object([[SERVER_INFO, who(server, revision)]])],
    ]).compact();
}
