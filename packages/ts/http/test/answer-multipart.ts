// What this package answers for a vector of `vectors/http/multipart/`, as the Rust crate's
// `tests/vectors.rs` describes it: a form in parts read from a body, one part of a name asked for,
// the boundary a `Content-Type` names, and whether a name is safe as a file's.

import { type Fields, fields, number, text } from '../../tools/vectors.ts';
import { Boundary, Multipart, MultipartLimits, safeName } from '../src/index.ts';

/** The limits a case is read within: the reader's own, but for each it names. */
function limits(input: Fields): MultipartLimits {
    let held = new MultipartLimits();
    if (input['most_bytes'] !== undefined) {
        held = held.bytes(number(input['most_bytes']));
    }
    if (input['most_parts'] !== undefined) {
        held = held.parts(number(input['most_parts']));
    }
    if (input['most_header_bytes'] !== undefined) {
        held = held.headerBytes(number(input['most_header_bytes']));
    }
    if (input['most_part_bytes'] !== undefined) {
        held = held.partBytes(number(input['most_part_bytes']));
    }
    if (input['most_name_bytes'] !== undefined) {
        held = held.nameBytes(number(input['most_name_bytes']));
    }
    return held;
}

/** What a case below `multipart/` asks, by its `path`. */
export function multipart(input: Fields, path: string): unknown {
    if (path.startsWith('multipart/boundary/')) {
        fields(input, ['case', 'content_type']);
        return Boundary.of(text(input['content_type']))?.text ?? null;
    }
    if (path.startsWith('multipart/name/')) {
        fields(input, ['case', 'text']);
        return safeName(text(input['text'])) !== undefined;
    }
    fields(input, [
        'case',
        'boundary',
        'body',
        'name',
        'most_bytes',
        'most_parts',
        'most_header_bytes',
        'most_part_bytes',
        'most_name_bytes',
    ]);
    const boundary = Boundary.read(text(input['boundary']));
    if (boundary === undefined) {
        throw new TypeError(`${JSON.stringify(input['boundary'])} is no boundary`);
    }
    // A refusal is a `MultipartError`, whose kind and places the runner answers with.
    const read = Multipart.read(text(input['body']), boundary, limits(input));
    if (path.startsWith('multipart/get/')) {
        return read.get(text(input['name']))?.text() ?? null;
    }
    if (!path.startsWith('multipart/read/')) {
        throw new TypeError(`${path} is no case of a form in parts`);
    }
    return {
        parts: read.parts().map((part) => ({
            name: part.name,
            file_name: part.fileName ?? null,
            safe_name: part.safeName() ?? null,
            content_type: part.contentType() ?? null,
            headers: part.headers(),
            content: part.text(),
            at: part.at,
        })),
        repeated: read.repeated() ?? null,
    };
}
