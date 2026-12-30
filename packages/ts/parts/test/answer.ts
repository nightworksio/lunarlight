// What this package answers for a vector of `vectors/parts/`, whose shapes are written at the head
// of `crates/lunarlight-parts/tests/vectors.rs`. The kind of a case is its directory.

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
    type Activation,
    Asking,
    type Attributes,
    type Axis,
    type Dialog,
    type Direction,
    type Does,
    type Focus,
    type Key,
    Leaving,
    List,
    type Mark,
    type Move,
    Notices,
    PartsError,
    type Plan,
    type Pressed,
    type Refused,
    type Role,
    Shelf,
    type Step,
    Tabs,
    type Turn,
    type Urgency,
    type View,
    type Walked,
    type Way,
    byHand,
    dialogAttributes,
    fieldAttributes,
    id,
    region,
    settle,
    uncopied,
    unkeptBy,
    written,
} from '../src/index.ts';

/** What a refusal of a list names beside its kind: the place of the second key. */
export const places: Places = placesNamed('at');

/** Attributes as a vector writes them: `null` for one the element is to lose. */
function attributes(all: Attributes | undefined): unknown {
    return all === undefined
        ? null
        : Object.fromEntries(Object.entries(all).map(([name, value]) => [name, value ?? null]));
}

/** What each step of `input` is: its word, and what it is given. */
function steps(input: Fields): readonly (readonly [string, unknown])[] {
    return list(input['steps']).map((step) => {
        if (typeof step === 'string') {
            return [step, undefined];
        }
        const [only] = Object.entries(fields(step));
        return only ?? ['', undefined];
    });
}

function unknown(word: string): never {
    throw new TypeError(`no step ${word}`);
}

/** The key a vector writes as pressed: by its name alone, or beside whether Shift was held. */
function pressed(given: unknown): Pressed {
    if (typeof given === 'string') {
        return given as Key;
    }
    const { key, shift } = fields(given, ['key', 'shift', 'page']);
    return { key: text(key) as Key, shift: shift === true };
}

/** The keys of a list: a list of them, or how many there are. */
function rows(given: unknown): readonly string[] {
    return typeof given === 'number'
        ? Array.from({ length: given }, (_, at) => String(at))
        : list(given).map(text);
}

function view(given: unknown): View {
    const { top, height, beyond } = fields(given, ['top', 'height', 'beyond']);
    return { top: number(top), height: number(height), beyond: number(beyond ?? 0) };
}

function moved(to: Move | undefined): unknown {
    return to ?? null;
}

/** What a step came to, as a vector writes it. */
function walked(came: Walked | undefined): unknown {
    return came ?? null;
}

/** The mark a vector writes as `given`. */
function markOf(given: unknown): Mark {
    const known = ['active', 'at', 'first', 'into', 'rows'];
    const { active, at, first, into, rows: seen } = fields(given, known);
    return {
        active: active === null ? undefined : text(active),
        at: number(at),
        first: number(first),
        into: number(into),
        rows: list(seen).map((row) => {
            const { key, height } = fields(row, ['key', 'height']);
            return { key: text(key), height: number(height) };
        }),
    };
}

function changed(all: List, given: unknown): unknown {
    const { rows: keys, top } = fields(given, ['rows', 'top']);
    try {
        const change = all.change(rows(keys), number(top));
        return { ...change, moved: moved(change.moved) };
    } catch (error) {
        if (error instanceof PartsError) {
            return { error: error.kind, ...places(error) };
        }
        throw error;
    }
}

function listStep(all: List, [word, given]: readonly [string, unknown]): unknown {
    const of = (): Fields => fields(given);
    switch (word) {
        case 'press':
            return walked(all.press(pressed(given), number(of()['page'])));
        case 'step':
            return walked(all.step(text(of()['step']) as Step, number(of()['page'])));
        case 'step_choosing':
            return walked(all.stepChoosing(text(of()['step']) as Step, number(of()['page'])));
        case 'step_from': {
            const { from, order, step, page } = of();
            const keys = list(order).map(text);
            return walked(all.stepFrom(text(from), keys, text(step) as Step, number(page)));
        }
        case 'go':
            return moved(all.go(text(given)));
        case 'choose':
            all.choose(given === null ? undefined : text(given));
            return null;
        case 'toggle':
            all.toggle(text(given));
            return null;
        case 'chosen':
            return all.chosen();
        case 'is_chosen':
            return all.isChosen(text(given));
        case 'measure':
            return all.measure(text(of()['key']), number(of()['height']));
        case 'draw': {
            const drawn = all.draw(view(given));
            return { ...drawn, kept: drawn.kept ?? null };
        }
        case 'reveal':
            return all.reveal(view(given)) ?? null;
        case 'change':
            return changed(all, given);
        case 'mark': {
            const mark = all.mark(view(given));
            return { ...mark, active: mark.active ?? null };
        }
        case 'resume': {
            const back = all.resume(markOf(of()['mark']), number(of()['height']));
            return { ...back, moved: moved(back.moved) };
        }
        case 'row':
            return attributes(all.row(text(given)));
        case 'link':
            return attributes(all.link(text(given)));
        case 'attributes':
            return attributes(all.attributes());
        case 'holder':
            return attributes(all.holder());
        case 'place': {
            const key = text(given);
            return { at: all.place(key) ?? null, top: all.top(key) ?? null };
        }
        case 'height':
            return all.height;
        default:
            return unknown(word);
    }
}

function listOf(input: Fields): List {
    const focus = optional(input['focus']);
    const across = optional(input['across']);
    return new List(text(input['id']), text(input['role']) as Role, rows(input['rows']), {
        guess: number(input['guess']),
        several: input['several'] === true,
        ...(focus === undefined ? {} : { focus: focus as Focus }),
        ...(across === undefined ? {} : { across: across as Direction }),
    });
}

function planOf(input: Fields): Plan {
    return { wanted: list(input['wanted']).map(text), last: text(input['last']) };
}

/** The element the focus goes to by the plan of `input`, in the page it describes. */
function settled(input: Fields): string | null {
    return settle(planOf(input), (one) => list(input['there']).includes(one)) ?? null;
}

function dialog(input: Fields): unknown {
    const help = optional(input['help']);
    const first = optional(input['first']);
    const opened: Dialog = {
        id: text(input['id']),
        name: input['name'] as Dialog['name'],
        urgent: input['urgent'] === true,
        back: planOf(input),
        ...(help === undefined ? {} : { help }),
        ...(first === undefined ? {} : { first }),
    };
    return {
        attributes: attributes(dialogAttributes(opened)),
        opened: opened.first ?? null,
        closed: settled(input),
    };
}

function tabStep(tabs: Tabs, [word, given]: readonly [string, unknown]): unknown {
    const turned = (turn: Turn | undefined): unknown => turn ?? null;
    switch (word) {
        case 'press':
            return turned(tabs.press(pressed(given)));
        case 'go':
            return turned(tabs.go(text(given)));
        case 'left':
            tabs.left();
            return null;
        case 'tab':
            return attributes(tabs.tab(text(given)));
        case 'panel': {
            const { tab, reached } = fields(given, ['tab', 'reached']);
            return attributes(tabs.panel(text(tab), reached === true));
        }
        case 'attributes':
            return attributes(tabs.attributes());
        default:
            return unknown(word);
    }
}

function tabsOf(input: Fields): Tabs {
    return new Tabs(
        text(input['id']),
        list(input['tabs']).map(text),
        text(input['activation']) as Activation,
        text(input['axis']) as Axis,
        text(input['direction']) as Direction,
    );
}

function asked(asking: Asking<string>, [word, given]: readonly [string, unknown]): Does {
    const of = (): Fields => fields(given);
    switch (word) {
        case 'typed':
            return asking.typed(text(of()['text']), number(of()['at_ms']));
        case 'tick':
            return asking.tick(number(given));
        case 'again':
            return asking.again(number(given));
        case 'answered':
            return asking.answered(number(of()['number']), text(of()['answer']));
        case 'failed':
            return asking.failed(number(given));
        case 'clear':
            return asking.clear();
        default:
            return unknown(word);
    }
}

function askStep(asking: Asking<string>, step: readonly [string, unknown]): unknown {
    const { drops, asks, says } = asked(asking, step);
    return {
        drops: drops ?? null,
        asks: asks ?? null,
        says: says ?? null,
        state: asking.state,
        good: asking.good ?? null,
        due_ms: asking.dueMs ?? null,
    };
}

function leaveStep(leaving: Leaving, [word, given]: readonly [string, unknown]): unknown {
    switch (word) {
        case 'changed':
            leaving.changed(text(given));
            return leaving.isUnsaved;
        case 'saved':
            leaving.saved(text(given));
            return leaving.isUnsaved;
        case 'leave': {
            const leave = leaving.leave(text(given) as Way);
            return leave.name === 'stay'
                ? { stay: { back: leave.back, ask: leave.ask } }
                : leave.name;
        }
        case 'answered':
            return leaving.answered(given === true) ?? null;
        default:
            return unknown(word);
    }
}

/** A key, or why there is none, as a vector writes it. */
function keyed(key: { readonly key: string } | Refused): unknown {
    return 'key' in key ? key.key : key;
}

function shelfStep(shelf: Shelf, [word, given]: readonly [string, unknown]): unknown {
    switch (word) {
        case 'key':
            return keyed(shelf.key(text(given)));
        case 'keep': {
            const { name, value, times } = fields(given, ['name', 'value', 'times']);
            return keyed(shelf.keep(text(name), text(value).repeat(number(times))));
        }
        case 'name_of':
            return shelf.nameOf(text(given)) ?? null;
        default:
            return unknown(word);
    }
}

/** What a case of each kind may hold. */
const KNOWN: Readonly<Record<string, readonly string[]>> = {
    id: ['of', 'keys'],
    writing: ['texts'],
    list: ['id', 'role', 'guess', 'rows', 'focus', 'across', 'several', 'steps'],
    focus: ['wanted', 'last', 'there'],
    dialog: ['id', 'name', 'help', 'urgent', 'first', 'wanted', 'last', 'there'],
    tabs: ['id', 'tabs', 'activation', 'axis', 'direction', 'steps'],
    notice: ['urgency', 'texts'],
    field: ['id', 'helped', 'wrong', 'required'],
    asking: ['pause_ms', 'steps'],
    leaving: ['steps'],
    copying: ['asked'],
    'by-hand': ['elements'],
    shelf: ['prefix', 'steps'],
    thrown: ['thrown'],
};

/** What this package answers for `given`, by its kind. */
export function answer(given: Fields): unknown {
    const kind = text(given['kind']);
    const input = fields(given, ['kind', ...(KNOWN[kind] ?? [])]);
    switch (kind) {
        case 'id':
            return Object.fromEntries(
                list(input['keys'])
                    .map(text)
                    .map((key) => [key, id(text(input['of']), key)]),
            );
        case 'writing':
            return list(input['texts']).map((given) => {
                if (given === null) {
                    return written();
                }
                const { language, direction } = fields(given);
                return written({
                    language: text(language),
                    direction: text(direction) as Direction,
                });
            });
        case 'list': {
            const all = listOf(input);
            return steps(input).map((step) => listStep(all, step));
        }
        case 'focus':
            return settled(input);
        case 'dialog':
            return dialog(input);
        case 'tabs': {
            const tabs = tabsOf(input);
            return steps(input).map((step) => tabStep(tabs, step));
        }
        case 'notice': {
            const notices = new Notices();
            return {
                region: attributes(region(text(input['urgency']) as Urgency)),
                written: list(input['texts']).map((one) => notices.say(text(one))),
            };
        }
        case 'field': {
            const field = fieldAttributes({
                id: text(input['id']),
                helped: input['helped'] === true,
                wrong: input['wrong'] === true,
                required: input['required'] === true,
            });
            return Object.fromEntries(
                Object.entries(field).map(([element, all]) => [
                    element,
                    attributes(all as Attributes),
                ]),
            );
        }
        case 'asking': {
            const asking = new Asking<string>(number(input['pause_ms']));
            return steps(input).map((step) => askStep(asking, step));
        }
        case 'leaving': {
            const leaving = new Leaving();
            return steps(input).map((step) => leaveStep(leaving, step));
        }
        case 'copying': {
            return list(input['asked']).map((one) => {
                const asked = fields(one, ['there', 'focused', 'gesture', 'thrown']);
                const gesture = asked['gesture'];
                return uncopied(
                    {
                        there: asked['there'] === true,
                        focused: asked['focused'] === true,
                        gesture: typeof gesture === 'boolean' ? gesture : undefined,
                    },
                    text(asked['thrown']),
                );
            });
        }
        case 'by-hand': {
            return list(input['elements']).map((one) => {
                const element = fields(one, ['tag', 'type']);
                return byHand(text(element['tag']), text(element['type']));
            });
        }
        case 'shelf': {
            const shelf = Shelf.of(text(input['prefix']));
            return shelf instanceof Shelf
                ? steps(input).map((step) => shelfStep(shelf, step))
                : shelf;
        }
        case 'thrown':
            return list(input['thrown']).map((one) => unkeptBy(text(one)));
        default:
            throw new TypeError(`no kind of case ${kind}`);
    }
}
