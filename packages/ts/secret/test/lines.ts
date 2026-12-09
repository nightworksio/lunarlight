// What this package makes of a line another service wrote, as `vectors/secret/withheld/` writes
// each answer: in Node and inside workerd.

import {
    Withholder,
    isSecret,
    login,
    withheld,
    withheldBy,
    withheldText,
    withoutCredentials,
    withoutQuery,
} from '../src/index.ts';

const worded = Withholder.of('(set, not shown)') ?? Withholder.of();

/** Every answer the vectors hold for `line`, in their order. */
export function answered(line: string): unknown {
    return {
        withheld: withheld(line),
        text: withheldText(line),
        query: withoutQuery(line),
        credentials: withoutCredentials(line),
        none: withheldBy(line, () => false),
        all: withheldBy(line, () => true),
        secret: isSecret(line),
        login: login(line) ?? null,
        worded: worded.withheldText(line),
        marker: Withholder.of(line) !== undefined,
    };
}
