// What the tests compare the matcher with: a matcher worked out from the definition, slow and
// plainly right.

/** Whether the characters `text` match those of `glob`, a segment of `*`, `?` and characters. */
function segment(glob: readonly string[], text: readonly string[]): boolean {
    const [first, ...rest] = glob;
    if (first === undefined) {
        return text.length === 0;
    }
    if (first === '*') {
        return text.some((_, at) => segment(rest, text.slice(at))) || segment(rest, []);
    }
    return text.length > 0 && (first === '?' || first === text[0]) && segment(rest, text.slice(1));
}

/** Whether the segments `paths` match the segments `globs`, a `**` alone any number with `deep`. */
function walk(globs: readonly string[], paths: readonly string[], deep: boolean): boolean {
    const [first, ...rest] = globs;
    if (first === undefined) {
        return paths.length === 0;
    }
    if (first === '**' && deep) {
        return rest.length === 0
            ? paths.length > 0
            : paths.some((_, at) => walk(rest, paths.slice(at), deep)) || walk(rest, [], deep);
    }
    const [path, ...after] = paths;
    return (
        path !== undefined &&
        segment(Array.from(first), Array.from(path)) &&
        walk(rest, after, deep)
    );
}

/**
 * Whether `path` matches `glob`, a glob of `*`, `?` and `**` alone, worked out from the definition
 * one segment at a time and by trying every split.
 */
export function reference(glob: string, path: string, deep: boolean): boolean {
    return walk(glob.split('/'), path.split('/'), deep);
}
