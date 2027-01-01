// The words a renderer says around a report's findings: in English as the crate's catalog has them,
// or in the language of whoever reads the report.

import type { Message, Said } from '@nightworksio/lunarlight-said';

/** What puts what a message says into the language of a reader, where it has words for it. */
export type Say = (said: Said) => string | undefined;

/** `message` as `say` puts it, and in English where there is no `say` or it has no words for it. */
export function words(message: Message, say: Say | undefined): string {
    return say?.(message.said) ?? message.english;
}
