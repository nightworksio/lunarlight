// What this package answers for a vector of `vectors/shortcuts/`, whose shapes are written at the
// head of `crates/lunarlight-shortcuts/tests/vectors.rs`. The kind of a case is its directory.

import {
    type Fields,
    type Places,
    fields,
    list,
    number,
    optional,
    placesNamed,
    text,
} from '../../tools/vectors.ts';
import {
    type Input,
    Keys,
    type Modifier,
    type Platform,
    type Press,
    type Shortcut,
    ShortcutError,
    Shortcuts,
    Stroke,
    type Typing,
    type Way,
    type Written,
    english,
    inputOf,
    keeper,
    platformOf,
} from '../src/index.ts';

/** What a refusal of a shortcut names beside its kind: its place, and the other's. */
export const places: Places = placesNamed('at', 'with');

/** Each of `texts` as keys. */
function read(texts: unknown): Keys[] {
    return list(texts).map((one) => Keys.read(text(one)));
}

/** The shortcut a vector writes. */
function shortcut(given: unknown): Shortcut<string, string> {
    const one = fields(given, [
        'does',
        'scope',
        'keys',
        'label',
        'typing',
        'repeats',
        'takes_over',
        'character',
    ]);
    return {
        does: text(one['does']),
        label: text(one['label'] ?? ''),
        scope: text(one['scope']),
        keys: read(one['keys']),
        ...(one['typing'] === undefined ? {} : { typing: text(one['typing']) as Typing }),
        ...(one['repeats'] === undefined ? {} : { repeats: one['repeats'] === true }),
        ...(one['takes_over'] === undefined ? {} : { takesOver: one['takes_over'] === true }),
        ...(one['character'] === undefined ? {} : { character: text(one['character']) as Way }),
    };
}

/** The platform a vector names. */
function platform(input: Fields): Platform {
    return text(input['platform'] ?? 'other') as Platform;
}

/** The list a vector writes. */
function shortcuts(input: Fields): Shortcuts<string, string> {
    const scopes = list(input['scopes']).map((given) => {
        const [name, alone] = list(given);
        return { name: text(name), alone: alone === true };
    });
    return new Shortcuts(
        platform(input),
        number(input['pause_ms'] ?? 0),
        scopes,
        list(input['shortcuts']).map(shortcut),
    );
}

/** The press a vector writes. */
function press(given: unknown): Press {
    const one = fields(given, ['key', 'code', 'held', 'typing', 'is', 'key_code']);
    const known = ['alt_graph', 'repeated', 'composing'];
    const is = list(one['is']).map(text);
    if (!is.every((name) => known.includes(name))) {
        throw new TypeError(`${is.join(', ')} is nothing of a press`);
    }
    return {
        key: text(one['key']),
        code: text(one['code']),
        held: list(one['held']).map(text) as Modifier[],
        altGraph: is.includes('alt_graph'),
        typing: optional(one['typing']) as Input | undefined,
        repeated: is.includes('repeated'),
        composing: is.includes('composing'),
        keyCode: number(one['key_code'] ?? 0),
    };
}

/** What `change` answers, or its refusal as a vector writes one. */
function changed(change: () => boolean): unknown {
    try {
        return change();
    } catch (error) {
        if (error instanceof ShortcutError) {
            return { error: error.kind, ...places(error) };
        }
        throw error;
    }
}

/** What one step of a vector comes to. */
function step(all: Shortcuts<string, string>, given: unknown): unknown {
    const one = fields(given, [
        'press',
        'at_ms',
        'decline',
        'open',
        'close',
        'turn',
        'on',
        'remap',
        'keys',
        'restore',
    ]);
    if (one['press'] !== undefined) {
        const answer = all.press(press(one['press']), number(one['at_ms']));
        return answer.name === 'act' ? { act: answer.does } : answer.name;
    }
    if (one['decline'] === true) {
        all.decline();
        return null;
    }
    if (one['open'] !== undefined) {
        return all.open(text(one['open']));
    }
    if (one['close'] !== undefined) {
        return all.close(text(one['close']));
    }
    if (one['turn'] !== undefined) {
        return all.turn(text(one['turn']), one['on'] === true);
    }
    if (one['remap'] !== undefined) {
        return changed(() => all.remap(text(one['remap']), read(one['keys'])));
    }
    return changed(() => all.restore(text(one['restore'])));
}

/** Keys written out, as a vector writes them. */
function writtenOf({ shown, spoken, aria }: Written): unknown {
    return { shown, spoken, aria: aria ?? null };
}

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    const listed = ['scopes', 'shortcuts'];
    switch (text(kind)) {
        case 'read':
            return Keys.read(text(fields(rest, ['keys'])['keys'])).toString();
        case 'keeper':
            return Object.fromEntries(
                list(fields(rest, ['strokes'])['strokes']).map((given) => {
                    const stroke = Stroke.read(text(given));
                    return [
                        given,
                        {
                            apple: keeper(stroke, 'apple') ?? null,
                            other: keeper(stroke, 'other') ?? null,
                        },
                    ];
                }),
            );
        case 'list':
            return shortcuts(fields(rest, listed)).help('other', english).length;
        case 'press': {
            const all = shortcuts(fields(rest, [...listed, 'platform', 'pause_ms', 'steps']));
            return list(rest['steps']).map((one) => step(all, one));
        }
        case 'help': {
            const all = shortcuts(fields(rest, [...listed, 'platform']));
            return all
                .help(platform(rest), english)
                .map((one) => ({ ...one, keys: one.keys.map(writtenOf) }));
        }
        case 'field':
            return list(fields(rest, ['elements'])['elements']).map((given) => {
                const [tag, type, editable] = list(given);
                return inputOf(text(tag), text(type), editable === true) ?? null;
            });
        case 'platform':
            return Object.fromEntries(
                list(fields(rest, ['names'])['names'])
                    .map(text)
                    .map((name) => [name, platformOf(name)]),
            );
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}
