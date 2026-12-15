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

/** Whether the platform's `URL` refuses an item the standard takes, for the reason of ACE_HOST. */
export function differs(kind: string, item: unknown, expected: unknown): boolean {
    const text = asked(kind, item, expected);
    return text !== undefined && aceHost(text[1]) && !URL.canParse(text[0]);
}

/** `vectors` without the items the platform answers otherwise, and how many those were. */
export function answerable(vectors: readonly Vector[]): [Vector[], number] {
    let passed = 0;
    const kept = vectors.map((vector) => {
        const kind = String(vector.input['kind']);
        const key = kind === 'wpt/parse' ? 'cases' : kind === 'wpt/host' ? 'hosts' : 'urls';
        const items = vector.input[key] as readonly unknown[];
        const { ok } = vector.expect as { readonly ok: readonly unknown[] };
        const keep = items.map((item, at) => !differs(kind, item, ok[at]));
        passed += keep.filter((kept) => !kept).length;
        return {
            ...vector,
            input: { ...vector.input, [key]: items.filter((_, at) => keep[at]) },
            expect: { ok: ok.filter((_, at) => keep[at]) },
        };
    });
    return [kept, passed];
}
