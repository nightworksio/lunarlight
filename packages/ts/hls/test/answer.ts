// What this package answers for a vector of `vectors/hls/`, whose shapes are written at the head of
// `crates/lunarlight-hls/tests/vectors.rs`. The kind of a case is its first directory, `read`,
// `rewrite`, `every` or `value`, which `cases.ts` hands over as `kind`, and a case of any other is refused
// rather than answered as one it resembles.
//
// Every text a rewrite writes is read back, and its addresses are those the case replaced, in
// their places, as the Rust runner holds them.

import { lossy, utf8 } from '@nightworksio/lunarlight-shared';
import { fromBase64, hex } from '@nightworksio/lunarlight-encoding';

import { type Fields, fields, list, number, optional, text } from '../../tools/vectors.ts';
import {
    type Address,
    Limits,
    Options,
    type Playlist,
    Value,
    Variables,
    read,
    readEvery,
} from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'read':
            return reading(rest);
        case 'rewrite':
            return rewriting(rest);
        case 'every':
            return everything(rest);
        case 'value':
            return typing(rest);
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** What a case of `read/` or `rewrite/` hands over. */
interface Reading {
    readonly bytes: Uint8Array;
    readonly options: Options;
    readonly replace: Fields | undefined;
}

/** The playlist, the options and the replacements of a case. */
function readingOf(rest: Fields): Reading {
    const input = fields(rest, [
        'playlist',
        'playlist_base64',
        'address',
        'imported',
        'limits',
        'replace',
    ]);
    const [written, base64] = [optional(input['playlist']), optional(input['playlist_base64'])];
    if ((written === undefined) === (base64 === undefined)) {
        throw new TypeError('a playlist is a text or base64, one of them');
    }
    const bytes = written === undefined ? fromBase64(base64 ?? '') : utf8(written);
    if (bytes === undefined) {
        throw new TypeError(`${String(base64)} is no base64`);
    }
    let imported: Variables | undefined;
    if (input['imported'] !== undefined) {
        imported = new Variables();
        for (const pair of list(input['imported'])) {
            const [name, value] = list(pair).map(text) as [string, string];
            const more: Variables | undefined = imported.with(name, value);
            if (more === undefined) {
                throw new TypeError(`${name} and ${value} are no variable`);
            }
            imported = more;
        }
    }
    const address = optional(input['address']);
    const options = new Options({
        limits: limitsOf(input['limits']),
        ...(address === undefined ? {} : { address }),
        ...(imported === undefined ? {} : { imported }),
    });
    const replace = input['replace'] === undefined ? undefined : fields(input['replace']);
    return { bytes, options, replace };
}

/** The limits a case sets, or the defaults. */
function limitsOf(value: unknown): Limits {
    if (value === undefined) {
        return new Limits();
    }
    const set = fields(value, ['bytes', 'lines', 'expanded']);
    return new Limits()
        .bytes(number(set['bytes']))
        .lines(number(set['lines']))
        .expanded(number(set['expanded']));
}

/** An address of the text `bytes` are, in the vectors' shape. */
function found(address: Address, bytes: Uint8Array): unknown {
    return {
        line: address.line,
        role: address.role,
        tag: address.tag ?? null,
        attribute: address.attribute ?? null,
        written: lossy(bytes.subarray(...address.span)),
        reference: address.reference,
        resolved: address.resolved ?? null,
    };
}

/** A playlist read, in the vectors' shape. */
function shown(playlist: Playlist, bytes: Uint8Array): unknown {
    return {
        kind: playlist.kind,
        version: playlist.version?.toString() ?? null,
        tags: playlist.tags.map((tag) => ({
            line: tag.line,
            name: tag.name,
            value: tag.value ?? null,
            attributes: tag.attributes.map((attribute) => [
                attribute.name,
                attribute.value.written(),
            ]),
        })),
        addresses: playlist.addresses.map((address) => found(address, bytes)),
        skipped: playlist.skipped.map((skipped) => ({
            line: skipped.line,
            reason: skipped.reason,
        })),
        variables: [...playlist.variables],
    };
}

/** What a case of `read/` answers. */
function reading(rest: Fields): unknown {
    const { bytes, options, replace } = readingOf(rest);
    if (replace !== undefined) {
        throw new TypeError('`replace` is for rewrites');
    }
    const playlist = read(bytes, options);
    const every = readEvery(bytes, options).addresses.map((one) =>
        JSON.stringify(found(one, bytes)),
    );
    for (const address of playlist.addresses) {
        if (!every.includes(JSON.stringify(found(address, bytes)))) {
            throw new Error('an address of the playlist is not among every one of the text');
        }
    }
    return shown(playlist, bytes);
}

/** What a case of `every/` answers. */
function everything(rest: Fields): unknown {
    const { bytes, options, replace } = readingOf(rest);
    if (replace === undefined) {
        throw new TypeError('every address is replaced by `replace`');
    }
    const replaced = new Map(Object.entries(replace).map(([from, to]) => [from, text(to)]));
    const every = readEvery(bytes, options);
    return {
        addresses: every.addresses.map((address) => found(address, bytes)),
        written: every.rewrite((address) => replaced.get(address.reference)),
    };
}

/** What a case of `rewrite/` answers, once the text it writes is read back. */
function rewriting(rest: Fields): string {
    const { bytes, options, replace } = readingOf(rest);
    if (replace === undefined) {
        throw new TypeError('a rewrite names `replace`');
    }
    const replaced = new Map(Object.entries(replace).map(([from, to]) => [from, text(to)]));
    const playlist = read(bytes, options);
    const written = playlist.rewrite((address) => replaced.get(address.reference));
    const again = read(written, options);
    const back = utf8(written);
    const held = (one: Playlist) => one.skipped.map(({ line, reason }) => `${line} ${reason}`);
    const wanted = playlist.addresses.map(
        (before) =>
            `${replaced.get(before.reference) ?? lossy(bytes.subarray(...before.span))} ${before.role}`,
    );
    const found = again.addresses.map(
        (after) => `${lossy(back.subarray(...after.span))} ${after.role}`,
    );
    if (
        found.join('\n') !== wanted.join('\n') ||
        again.tags.length !== playlist.tags.length ||
        held(again).join('\n') !== held(playlist).join('\n')
    ) {
        throw new Error('the rewrite does not read back as the addresses it replaced');
    }
    return written;
}

/** Each reading of one attribute value, as a vector of `value/` writes it. */
function typing(rest: Fields): unknown {
    const input = fields(rest, ['value']);
    const value = Value.of(text(input['value']));
    if (value === undefined) {
        return null;
    }
    const enumerated = value.asEnumerated() ?? null;
    const textOf = (read: number | undefined) => (read === undefined ? null : enumerated);
    const bytes = value.asHexBytes();
    const resolution = value.asResolution();
    return {
        quoted: value.asQuoted() ?? null,
        list: value.asList() ?? null,
        enumerated,
        integer: value.asInteger()?.toString() ?? null,
        hex: value.asHex() ?? null,
        hex_bytes: bytes === undefined ? null : hex(bytes),
        float: textOf(value.asFloat()),
        signed_float: textOf(value.asSignedFloat()),
        resolution: resolution?.map(String) ?? null,
    };
}
