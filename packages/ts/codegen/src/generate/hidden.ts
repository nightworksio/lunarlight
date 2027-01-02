// Where each type of a plan holds a secret, as the paths a table beside its shapes lists, as the Rust
// crate finds them: a dict prints whole, so what prints one leaves these out of it.
//
// A path is from a value of the type to a secret in it, its parts each after a `/`:
//
// - the name of a member, as the JSON writes it; `*` is any member of a map, and `*!a!b` any member
//   but `a` and `b`; `#` is any item of a list, and `#1` the second of a tuple;
// - `?kind=basic` goes on only where the member `kind` is `basic`, and `?kind!basic!none` only where
//   it is neither, which no variant is, so that such a value is a secret whole;
// - `@Node` goes on with the paths of the type `Node`.
//
// So a path with no part is the value itself. In a name, each of `~/*?!#=@` is `~` and its place
// among them, as a JSON Pointer writes the first two.

import { append, byBytes, characters } from '@nightworksio/lunarlight-shared';

import { type Body, type Item, type Plan, type Planned, refers } from './plan.ts';
import { holds } from './secret.ts';

/** The characters a name has none of in a path: each is written as `~` and its place here. */
export const ESCAPED = '~/*?!#=@';

/** What may hold a secret: a word, and a value that is none of a union's, hold none. */
type Holding = Exclude<Body, { readonly kind: 'unrecognised' | 'words' }>;

/** The most paths a type has, and the characters of the longest, for another to list them as its own. */
const MOST_PATHS = 64;
const MOST_PATH_CHARS = 256;

/** `name` as a part of a path. */
function part(name: string): string {
    return name.replaceAll(/[~/*?!#=@]/gu, (one) => `~${String(ESCAPED.indexOf(one))}`);
}

/** The path of any member but those of `names`. */
function besides(names: readonly string[]): string {
    return ['/*', ...names.map(part)].join('!');
}

/**
 * The paths of each type of a plan. A type lists those of a type it holds as its own, so that one
 * look says every secret in it, but where that type holds itself, whose paths have no end, or has so
 * many that the table would outgrow the types: there its path says to go on with that one's.
 */
export class Hidden {
    readonly #paths = new Map<Item, readonly string[]>();
    readonly #holding: ReadonlySet<Item>;
    readonly #circular: ReadonlySet<Item>;

    constructor(plan: Plan) {
        this.#holding = new Set(plan.items.filter(holds));
        this.#circular = new Set([...this.#holding].filter(circular));
        for (const item of this.#holding) {
            this.#find(item);
        }
    }

    /** The paths of `item`, in the order of their bytes: none where it holds no secret. */
    of(item: Item): readonly string[] {
        return this.#paths.get(item) ?? [];
    }

    /** The paths of a value of `planned`. */
    within(planned: Planned): readonly string[] {
        switch (planned.kind) {
            case 'secret':
                return [''];
            case 'nullable':
                return this.within(planned.inner);
            case 'list':
                return this.within(planned.item).map((path) => `/#${path}`);
            case 'map':
                return this.within(planned.value).map((path) => `/*${path}`);
            case 'tuple':
                return planned.items.flatMap((item, at) =>
                    this.within(item).map((path) => `/#${String(at)}${path}`),
                );
            case 'item':
                return this.#nested(planned.item);
            default:
                return [];
        }
    }

    /** The paths of `item` where another type holds it. */
    #nested(item: Item): readonly string[] {
        const own = this.of(item);
        const long =
            own.length > MOST_PATHS || own.some((path) => characters(path) > MOST_PATH_CHARS);
        return long || this.#circular.has(item) ? [`/@${item.name}`] : own;
    }

    /** Finds the paths of `item`, those of each type it lists as its own first. */
    #find(item: Item): void {
        const next = [item];
        for (let at = next.at(-1); at !== undefined; at = next.at(-1)) {
            const named: Item[] = [];
            refers(at.body, named);
            const before = named.filter(
                (one) =>
                    this.#holding.has(one) && !this.#circular.has(one) && !this.#paths.has(one),
            );
            if (before.length > 0) {
                append(next, before);
                continue;
            }
            next.pop();
            const paths = at.secret === true ? [''] : this.#listed(at.body as Holding);
            this.#paths.set(at, [...new Set(paths)].sort(byBytes));
        }
    }

    /** The paths of a type of `body`, each type it holds found before. */
    #listed(body: Holding): string[] {
        switch (body.kind) {
            case 'struct':
            case 'variant': {
                const { fields, rest } = body.fields;
                const named = [
                    ...(body.kind === 'variant' ? [body.tag] : []),
                    ...fields.map(({ json }) => json),
                ];
                const others = besides(named);
                return [
                    ...fields.flatMap(({ json, type }) =>
                        this.within(type).map((path) => `/${part(json)}${path}`),
                    ),
                    ...(rest.kind === 'typed'
                        ? this.within(rest.type).map((path) => others + path)
                        : []),
                ];
            }
            case 'tagged': {
                const tag = `/?${part(body.tag)}`;
                return [
                    ...body.variants.flatMap(({ value, item }) =>
                        this.#nested(item).map((path) => `${tag}=${part(value)}${path}`),
                    ),
                    tag + body.variants.map(({ value }) => `!${part(value)}`).join(''),
                ];
            }
            case 'untagged':
                return body.options.flatMap((option) =>
                    option.kind === 'item' && option.item.body.kind === 'unrecognised'
                        ? [besides(option.item.body.known)]
                        : this.within(option),
                );
            case 'alias':
                return [...this.within(body.type)];
        }
    }
}

/** Whether `item` holds itself, through any type it names. */
function circular(item: Item): boolean {
    const seen = new Set<Item>();
    const next: Item[] = [];
    refers(item.body, next);
    for (let at = next.pop(); at !== undefined; at = next.pop()) {
        if (at === item) {
            return true;
        }
        if (!seen.has(at)) {
            seen.add(at);
            refers(at.body, next);
        }
    }
    return false;
}
