// The items of the vectors this package passes over, each where the platform's own `URL` reads a
// text otherwise than the URL Standard does, and why.
import type { Vector } from '../../tools/vectors.ts';

/**
 * Why a case is passed over here: the URL Standard reads a host of ASCII alone by lowering its
 * case, and refuses none for what UTS #46 would say of a label that starts with `xn--`. The
 * platform's `URL` reads such a host through UTS #46, and refuses `xn--`, `xn--a` or `xn--1ug`,
 * which writes a joiner alone. The crate answers each as the standard does; this package answers
 * through the platform.
 */
export const ACE_HOST =
    "the platform's URL reads an ASCII host with an xn-- label through UTS #46, which the URL Standard does not";

/** Whether `host` is ASCII alone, and holds a label that starts with `xn--` in any case. */
export function aceHost(host: string): boolean {
    return /^[\x00-\x7f]*$/u.test(host) && host.split('.').some((label) => /^xn--/iu.test(label));
}

/**
 * The text of an item a case asks of the platform, and the host the vector expects it to have,
 * where it expects a URL.
 */
function asked(kind: string, item: unknown, expected: unknown): [string, string] | undefined {
    if (expected === null) {
        return undefined;
    }
    if (kind === 'wpt/host') {
        return [`https://${String(item)}/x`, String(item)];
    }
    if (kind === 'wpt/parse') {
        const { input, base } = item as { readonly input: string; readonly base: string | null };
        const { hostname } = expected as { readonly hostname: string };
        return [base === null ? input : new URL(input, base).href, hostname];
    }
    return undefined;
}

/**
 * Whether an item a case asks of the platform has an ASCII host with an `xn--` label, which some
 * releases of the platform refuse for the reason of ACE_HOST. Which items those are does not hang
 * on the platform that is asked, so workerd's run and Node's pass over the same.
 */
export function aceCase(kind: string, item: unknown, expected: unknown): boolean {
    const text = asked(kind, item, expected);
    return text !== undefined && aceHost(text[1]);
}

/** Whether the platform's `URL` refuses an item the standard takes, for the reason of ACE_HOST. */
export function differs(kind: string, item: unknown, expected: unknown): boolean {
    const text = asked(kind, item, expected);
    return text !== undefined && aceHost(text[1]) && !URL.canParse(text[0]);
}

/** Whether an item of a case of `kind` is passed over, given what is expected of it. */
type Passed = (kind: string, item: unknown, expected: unknown) => boolean;

/** `vectors` with the items `passed` keeps, `vectors` with the items it passes over, and how many. */
export function parted(vectors: readonly Vector[], passed: Passed): [Vector[], Vector[], number] {
    let count = 0;
    const kept: Vector[] = [];
    const over: Vector[] = [];
    for (const vector of vectors) {
        const kind = String(vector.input['kind']);
        const key = kind === 'wpt/parse' ? 'cases' : kind === 'wpt/host' ? 'hosts' : 'urls';
        const items = vector.input[key] as readonly unknown[];
        const { ok } = vector.expect as { readonly ok: readonly unknown[] };
        const skip = items.map((item, at) => passed(kind, item, ok[at]));
        count += skip.filter(Boolean).length;
        const only = (side: boolean): Vector => ({
            ...vector,
            input: { ...vector.input, [key]: items.filter((_, at) => skip[at] === side) },
            expect: { ok: ok.filter((_, at) => skip[at] === side) },
        });
        kept.push(only(false));
        over.push(only(true));
    }
    return [kept, over, count];
}
