// What this package answers for a case, here and inside workerd: which of the modules it is given
// one after another it uses, why not, and what it makes of an error a module threw.

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import { handoff, translated } from '../src/index.ts';

/** A module as a case writes it: the functions it exports, and what its `versions` says. */
function module(written: unknown): unknown {
    if (typeof written !== 'object' || written === null) {
        return written;
    }
    const { exports, versions } = fields(written, ['exports', 'versions']);
    const exported = list(exports).map((name) => [text(name), () => undefined]);
    return { ...Object.fromEntries(exported), versions: () => JSON.stringify(versions) };
}

/** What a hand-off of `engine` at `version` says of each of the `modules`, and of `thrown`. */
export async function answer(input: Fields): Promise<unknown> {
    const { engine, version, asks, modules, thrown } = fields(input, [
        'engine',
        'version',
        'asks',
        'modules',
        'thrown',
    ]);
    const held = handoff<object>(text(engine), text(version), list(asks).map(text));
    const said: unknown[] = [[false, held.whyNot()]];
    for (const given of list(modules)) {
        said.push([await held.use(module(given)), held.whyNot() ?? null]);
    }
    const error = thrown === undefined ? undefined : fields(thrown, ['kind', 'message']);
    const made = translated(error, (kind, message) =>
        kind === 'known' ? new RangeError(message) : undefined,
    );
    return {
        said,
        thrown:
            made instanceof Error ? [made.name, made.message] : (optional(error?.['kind']) ?? null),
    };
}
