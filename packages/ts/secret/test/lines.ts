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

/** What a strict reading makes of `line`, as `vectors/secret/strict/` writes each answer. */
export function strictly(line: string): unknown {
    const strict = Withholder.of().strict();
    return {
        withheld: strict.withheld(line),
        all: strict.withheldBy(line, () => true),
        credentials: strict.withoutCredentials(line),
        path: strict.pathWithoutCredentials(line),
        worded: worded.strict().withheldText(line),
    };
}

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
