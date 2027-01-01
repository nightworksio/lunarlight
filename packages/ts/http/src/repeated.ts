// The name a form gives more than once.

/**
 * The first of `names`, in the order written, that is there again later, or nothing where each is
 * there once. The names are gone through twice, however many they are: a sender chooses them.
 */
export function firstRepeated(names: readonly string[]): string | undefined {
    const last = new Map(names.map((name, at) => [name, at]));
    return names.find((name, at) => last.get(name) !== at);
}
