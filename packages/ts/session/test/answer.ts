// What this package answers for a vector of `vectors/session/`, here and inside workerd, as
// `vectors/session/README.md` describes them.

import { Secret } from '@nightworksio/lunarlight-secret';

import { type Fields, drawing, fields, list, number, text } from '../../tools/vectors.ts';
import { type Carried, CrossSite, Form, Limits, SessionId, SessionKey } from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (kind) {
        case 'id':
            return id(rest);
        case 'key':
            return key(rest);
        case 'standing':
            return standing(rest);
        case 'site':
            return site(rest);
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

function id(input: Fields): unknown {
    const { drawn } = fields(input, ['drawn']);
    const id = SessionId.draw(drawing(text(drawn)));
    return { id: id.expose(), key: id.key().toString() };
}

function key(input: Fields): unknown {
    const { presented, written } = fields(input, ['presented', 'written']);
    const key =
        presented === undefined ? SessionKey.read(text(written)) : SessionKey.of(text(presented));
    return { key: key.toString() };
}

/** The time a vector writes in RFC 3339. */
function instant(written: unknown): Date {
    return new Date(text(written));
}

function standing(input: Fields): unknown {
    const { created, seen, now, idle, absolute } = fields(input, [
        'created',
        'seen',
        'now',
        'idle',
        'absolute',
    ]);
    let limits = Limits.of();
    if (idle !== undefined) {
        limits = limits.idle(number(idle));
    }
    if (absolute !== undefined) {
        limits = limits.absolute(number(absolute));
    }
    // Past what a double holds apart, the README writes it tagged.
    const left = limits.left(instant(created), instant(now));
    return {
        standing: limits.standing(instant(created), instant(seen), instant(now)),
        left: Number.isSafeInteger(left) ? left : { $integer: BigInt(left).toString() },
    };
}

/** What a request carries of a header a vector writes as `null`, a string or a list of strings. */
function carried(value: unknown): Carried {
    if (value === null) {
        return null;
    }
    return Array.isArray(value) ? list(value).map(text) : text(value);
}

function site(input: Fields): unknown {
    const { origins, method, site, origin, form } = fields(input, [
        'origins',
        'method',
        'site',
        'origin',
        'form',
    ]);
    const check = CrossSite.of(list(origins).map(text));
    let held;
    if (form !== undefined) {
        const { expected, presented } = fields(form, ['expected', 'presented']);
        held = new Form(new Secret(text(expected)), presented === null ? null : text(presented));
    }
    return { sent: check.check(text(method), carried(site), carried(origin), held) };
}
