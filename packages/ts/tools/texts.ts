// Every short text of a few pieces, which a test asks the same of where no list of cases could
// hold them all.
// Every package's tests that try all of a small alphabet make their texts here.

/** Every text of up to `longest` of `pieces`, each joined as it is, the shortest first. */
export function textsOf(pieces: readonly string[], longest: number): string[] {
    const all = [''];
    let last = [''];
    for (let step = 0; step < longest; step += 1) {
        last = last.flatMap((text) => pieces.map((piece) => text + piece));
        all.push(...last);
    }
    return all;
}
