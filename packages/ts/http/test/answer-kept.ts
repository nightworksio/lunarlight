// What this package answers for a vector of `vectors/http/cache-control/`, `vary/`, `entity-tag/` and
// `conditions/`, as the Rust crate's `tests/vectors.rs` describes each: what an answer says of being
// kept, and whether what is kept still holds.

import {
    type Fields,
    fields,
    hexBytes,
    list,
    number,
    optional,
    text,
} from '../../tools/vectors.ts';
import {
    CacheControl,
    type CacheDirective,
    Conditions,
    EntityTag,
    type Headers,
    Revision,
    notModifiedKeeps,
} from '../src/index.ts';

/** The directive a case writes: its name, or its name and its seconds. */
function directive(value: unknown): CacheDirective {
    if (typeof value === 'string') {
        return value as CacheDirective;
    }
    const [name, seconds] = list(value);
    return [text(name), number(seconds)] as unknown as CacheDirective;
}

/** The value a case reads, as one. */
function read(value: unknown): CacheControl {
    const kept = CacheControl.read(text(value));
    if (kept === undefined) {
        throw new TypeError(`${JSON.stringify(value)} is no Cache-Control`);
    }
    return kept;
}

/** The version a case writes, or nothing where there is none. */
function revision(value: unknown): Revision | undefined {
    if (value === null) {
        return undefined;
    }
    const written = fields(value, ['tag', 'modified']);
    const tag = EntityTag.read(optional(written['tag']) ?? '');
    const held = tag === undefined ? Revision.untold() : Revision.untold().tagged(tag);
    return written['modified'] === undefined ? held : held.modified(number(written['modified']));
}

/** The conditions of the request a case writes. */
function conditions(input: Fields): Conditions {
    const headers: Headers = list(input['headers']).map((pair) => {
        const [name, value] = list(pair);
        return [text(name), text(value)] as const;
    });
    return Conditions.read(text(input['method']), headers);
}

/** What a case below `conditions/` asks. */
function weighed(path: string, input: Fields): unknown {
    if (path.startsWith('conditions/kept/')) {
        fields(input, ['case', 'names', 'tagged']);
        const tagged = input['tagged'] === true;
        return list(input['names'])
            .map(text)
            .filter((name) => notModifiedKeeps(name, tagged));
    }
    const held = revision(input['revision']);
    if (path.startsWith('conditions/written/')) {
        fields(input, ['case', 'revision']);
        return held?.write();
    }
    fields(input, ['case', 'method', 'headers', 'revision']);
    if (path.startsWith('conditions/part/')) {
        return held !== undefined && conditions(input).letsAPartOf(held);
    }
    return conditions(input).weigh(held);
}

/** What a case of one of the four answers. */
export function kept(path: string, input: Fields): unknown {
    if (path.startsWith('conditions/')) {
        return weighed(path, input);
    }
    if (path.startsWith('entity-tag/sha256/')) {
        fields(input, ['case', 'hex']);
        return String(EntityTag.ofSha256(hexBytes(input['hex'])));
    }
    if (path.startsWith('entity-tag/')) {
        fields(input, ['case', 'text']);
        const tag = EntityTag.read(text(input['text']));
        return tag === undefined ? null : { weak: tag.weak, written: String(tag) };
    }
    if (path.startsWith('cache-control/write/')) {
        fields(input, ['case', 'directives']);
        return String(CacheControl.of(list(input['directives']).map(directive)));
    }
    fields(input, ['case', 'value']);
    if (path.startsWith('cache-control/unshared/')) {
        return String(read(input['value']).unshared());
    }
    return CacheControl.read(text(input['value']))?.toString() ?? null;
}
