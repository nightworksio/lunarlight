// The one way a package runs its vectors. Each package says how its inputs are
// answered, in `test/answer.ts`, and everything around that is here, for Node and
// for workerd alike.

/** A vector, without its seams. */
export interface Vector {
    readonly path: string;
    readonly input: Fields;
    readonly expect: unknown;
}

/** The fields of an object of a vector. */
export type Fields = Readonly<Record<string, unknown>>;

/** What a component answers for an input. It throws what the component throws. */
export type Answer = (input: Fields) => unknown;

/**
 * The components whose vectors have a seam, `<>`, in a text that may hold a credential's shape, to
 * keep a secret scanner from reading it, as `vectors/README.md` names them. In every other
 * component a `<>` is what it is.
 */
const SEAMED: ReadonlySet<unknown> = new Set(['oauth', 'redact', 'webhook']);

/** The vector `text` is, without its seams where its component has them. */
export function vector(path: string, text: string): Vector {
    const read = JSON.parse(text) as unknown;
    const seamed =
        typeof read === 'object' &&
        read !== null &&
        SEAMED.has((read as { readonly component?: unknown }).component);
    const { input, expect } = fields(seamed ? JSON.parse(text.replaceAll('<>', '')) : read, [
        'component',
        'case',
        'input',
        'expect',
    ]);
    return { path, input: fields(input), expect };
}

/** `value` as an object that has no field but `known`, if those are given. */
export function fields(value: unknown, known?: readonly string[]): Fields {
    if (typeof value !== 'object' || value === null || Array.isArray(value)) {
        throw new TypeError(`${JSON.stringify(value)} is no object`);
    }
    const unknown = Object.keys(value).filter((name) => known?.includes(name) === false);
    if (unknown.length > 0) {
        throw new TypeError(`this runner does not know how to answer ${unknown.join(', ')}`);
    }
    return value as Fields;
}

/** `value` as a list, which is empty where it was left out. */
export function list(value: unknown): readonly unknown[] {
    const held = value ?? [];
    if (!Array.isArray(held)) {
        throw new TypeError(`${JSON.stringify(value)} is no list`);
    }
    return held;
}

/** `value` as a text. */
export function text(value: unknown): string {
    if (typeof value !== 'string') {
        throw new TypeError(`${JSON.stringify(value)} is no text`);
    }
    return value;
}

/** `value` as a text, where it was not left out. */
export function optional(value: unknown): string | undefined {
    return value === undefined ? undefined : text(value);
}

/** What went wrong with each vector that `answer` does not answer as expected. */
export async function failures(vectors: readonly Vector[], answer: Answer): Promise<string[]> {
    const failed: string[] = [];
    // One after another: an answer may lean on what an earlier one left behind.
    for (const { path, input, expect } of vectors) {
        const answered = await outcome(answer, input);
        if (sorted(answered) !== sorted(expect)) {
            failed.push(`${path}\n  expected ${sorted(expect)}\n  answered ${sorted(answered)}`);
        }
    }
    return failed;
}

async function outcome(answer: Answer, input: Fields): Promise<unknown> {
    try {
        return { ok: await answer(input) };
    } catch (error) {
        // An error without a kind is none of the component's, and no vector expects it.
        const { kind } = error as { readonly kind?: unknown };
        return kind === undefined ? { thrown: String(error) } : { error: kind };
    }
}

/** `value` as JSON whose fields are in one order, since theirs says nothing. */
export function sorted(value: unknown): string {
    return JSON.stringify(value, (_, held: unknown) =>
        typeof held === 'object' && held !== null && !Array.isArray(held)
            ? Object.fromEntries(Object.entries(held).sort(byKey))
            : held,
    );
}

// By the UTF-16 code units of the key, as the sort with no comparator orders texts. Keys in one
// object differ, so two are never equal.
function byKey([one]: [string, unknown], [other]: [string, unknown]): number {
    return one < other ? -1 : 1;
}
