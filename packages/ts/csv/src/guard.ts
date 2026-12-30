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

/**
 * The first character a spreadsheet looks at for a sign: one that is none of what it passes over,
 * spaces, tabs and line ends.
 */
const LOOKED_AT = /[^ \t\r\n]/;

/** The `'`s before a cell. */
const GUARDS = /^'+/;

/**
 * A plain decimal number with a sign and nothing else: the sign, digits, and optionally one decimal
 * sign, a `.` or the `,` of the locales a file cut at `;` is written for, and digits. A spreadsheet
 * reads it as a number, or where its decimal sign is the other one as text, and runs nothing either
 * way; guarded it would be text in every locale, so a column of amounts would no longer add up. One
 * without a sign starts with none, and is no formula as it is.
 */
const NUMBER = /^[+-]\d+(?:[.,]\d+)?$/;

/**
 * Whether a spreadsheet would run `cell`: it starts with a tab or a carriage return, which OWASP
 * counts among the dangerous starts, or with a sign after what a spreadsheet passes over, and it is
 * no plain number.
 */
function formula(cell: string): boolean {
    if (NUMBER.test(cell)) {
        return false;
    }
    if (cell.startsWith('\t') || cell.startsWith('\r')) {
        return true;
    }
    // Where the cell is nothing but what is passed over, it starts with none of the signs.
    const first = cell.search(LOOKED_AT);
    return SIGNS.some((sign) => cell.startsWith(sign, first));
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
 * a formula, as OWASP advises, and as it is otherwise. A plain decimal number, as `-5`, `+5.5` and
 * `-12,50` are, is written as it is: a spreadsheet reads it as a number and runs nothing. A cell
 * that starts with `'`s before such a cell is guarded too, so {@link unguarded} gives back every
 * cell this was handed.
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
