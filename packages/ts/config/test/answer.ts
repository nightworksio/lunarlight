// What this package answers for a vector of `vectors/config/`, here and inside workerd, as the Rust
// crate's `tests/vectors.rs` describes them.

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import {
    dotted,
    Dotenv,
    type Format,
    get,
    Ini,
    type Limits,
    Marker,
    Regions,
    set,
} from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, limits: bounds, ...rest } = input;
    const { tags, ...sizes } =
        bounds === undefined ? {} : fields(bounds, ['bytes', 'lines', 'tags']);
    const limits: Limits = { ...sizes, yaml: { tags: tags === true } };
    const [format, how] = text(kind).split('/');
    switch (format) {
        case 'dotenv':
            return dotenv(how, rest, limits);
        case 'ini':
            return ini(how, rest, limits);
        case 'path':
            return path(how, rest, limits);
        case 'region':
            return region(how, rest);
        case 'ours':
            return ours(how, rest);
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

function dotenv(how: string | undefined, input: Fields, limits: Limits): unknown {
    const { text: written, key, value } = fields(input, ['text', 'key', 'value']);
    const file = Dotenv.read(text(written), limits);
    if (how === 'read') {
        return {
            settings: file
                .settings()
                .map(([name, held]) => ({ key: name, value: held.text, refers: held.refers })),
        };
    }
    if (how === 'set') {
        file.set(text(key), text(value));
        return file.text;
    }
    const removed = file.remove(text(key));
    return { text: file.text, removed };
}

function ini(how: string | undefined, input: Fields, limits: Limits): unknown {
    const {
        text: written,
        section,
        key,
        value,
    } = fields(input, ['text', 'section', 'key', 'value']);
    const file = Ini.read(text(written), limits);
    const named = section === null ? undefined : optional(section);
    if (how === 'read') {
        return {
            sections: file.sections(),
            settings: file.settings().map(([held, name, said]) => ({
                section: held ?? null,
                key: name,
                value: said,
            })),
        };
    }
    if (how === 'set') {
        file.set(named, text(key), text(value));
        return file.text;
    }
    const removed = file.remove(named, text(key));
    return { text: file.text, removed };
}

function path(how: string | undefined, input: Fields, limits: Limits): unknown {
    const {
        format,
        text: written,
        path: steps,
        value,
    } = fields(input, ['format', 'text', 'path', 'value']);
    if (how === 'dotted') {
        return dotted(text(steps));
    }
    const chosen = text(format) as Format;
    const named = list(steps).map(text);
    if (how === 'get') {
        return get(chosen, text(written), named, limits) ?? null;
    }
    return set(chosen, text(written), named, text(value), limits);
}

function region(how: string | undefined, input: Fields): unknown {
    const fieldsOf = fields(input, ['opens', 'closes', 'note', 'text', 'owner', 'body', 'desired']);
    const { opens, closes, note, text: written, owner, body, desired } = fieldsOf;
    const [inText, named, more] = [
        text(written),
        optional(owner) ?? '',
        optional(body ?? desired) ?? '',
    ];
    const regions = new Regions(text(opens), text(closes), optional(note));
    switch (how) {
        case 'put':
            return regions.put(inText, named, more);
        case 'within':
            return regions.within(inText, named) ?? null;
        case 'without':
            return regions.without(inText, named) ?? null;
        case 'carried':
            return regions.carried(inText, more);
        default:
            return { owners: regions.owners(inText), holds: regions.holds(inText) };
    }
}

function ours(how: string | undefined, input: Fields): unknown {
    const { prefix, text: written } = fields(input, ['prefix', 'text']);
    const [marked, file] = [text(prefix), text(written)];
    const marker = new Marker(marked);
    if (how === 'mark') {
        return marker.mark(file);
    }
    const { standing, rest } = marker.check(file);
    return standing === 'ours' ? { standing, rest } : { standing };
}
