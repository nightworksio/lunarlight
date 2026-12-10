// The guard on a cell a spreadsheet would run as a formula, and the way to take it off again.

/**
 * The signs a spreadsheet starts a formula with: `=`, `+`, `-` and `@`, and their full-width forms,
 * which a spreadsheet in an East Asian locale reads as the same signs.
 */
export const SIGNS: readonly string[] = [
    '=',
    '+',
    '-',
    '@',
    '\uff1d',
    '\uff0b',
    '\uff0d',
    '\uff20',
];

/** What a spreadsheet passes over before it looks for a sign: spaces, tabs and line ends. */
const SKIPPED = /^[ \t\r\n]*/;

/** The `'`s before a cell. */
const GUARDS = /^'*/;

/**
 * Whether a spreadsheet would run `cell`: it starts with a tab or a carriage return, which OWASP
 * counts among the dangerous starts, or with a sign after what a spreadsheet passes over.
 */
function formula(cell: string): boolean {
    if (cell.startsWith('\t') || cell.startsWith('\r')) {
        return true;
    }
    const after = cell.replace(SKIPPED, '');
    return SIGNS.some((sign) => after.startsWith(sign));
}

/**
 * Whether `cell` is guarded when written: a formula, or a formula with `'`s before it, so that the
 * guard is one a reader can take off again.
 */
function guards(cell: string): boolean {
    return formula(cell.replace(GUARDS, ''));
}

/**
 * `cell` as it is written so that no spreadsheet runs it: with a `'` before it where it would run as
 * a formula, as OWASP advises, and as it is otherwise. A cell that starts with `'`s before such a
 * cell is guarded too, so {@link unguarded} gives back every cell this was handed.
 */
export function guarded(cell: string): string {
    return guards(cell) ? `'${cell}` : cell;
}

/**
 * `cell` as it was before {@link guarded} guarded it: without the one `'` a guard puts before a
 * formula, and as it is otherwise. A cell that starts with `'` for its own sake reads as written.
 */
export function unguarded(cell: string): string {
    const rest = cell.slice(1);
    return cell.startsWith("'") && guards(rest) ? rest : cell;
}
