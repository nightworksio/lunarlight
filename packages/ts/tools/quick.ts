// How much a test asks of: all of it, or less where every mutant runs the tests.

/**
 * `thorough`, or `quick` where every mutant runs the tests (vitest.mutants.config.js): a test that
 * asks the same of much text, or times a bound, asks it of less there.
 */
export function quick<T>(thorough: T, quick: T): T {
    return process.env['LUNARLIGHT_QUICK'] === undefined ? thorough : quick;
}
