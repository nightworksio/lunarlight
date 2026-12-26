// Where the focus goes after an action.

/**
 * Where the browser's focus goes after something was done: the places the caller names, in its order
 * of preference, and the one that is always there, such as the heading of the page's main part, with
 * a `tabindex` of `-1`. Each is the id of an element.
 *
 * An element that has the focus and is taken out of the page drops it to the top, and a person who
 * does not see the page is lost there (WCAG 2.2, 2.4.3).
 */
export interface Plan {
    readonly wanted: readonly string[];
    readonly last: string;
}

/**
 * The element the focus goes to by `plan`: the first that `there` says is in the page and can take
 * it. Nothing where not even the last is, which is a fault of the page: the caller is to say so,
 * since the browser will have put the focus at the top.
 */
export function settle(plan: Plan, there: (id: string) => boolean): string | undefined {
    return [...plan.wanted, plan.last].find((id) => there(id));
}
