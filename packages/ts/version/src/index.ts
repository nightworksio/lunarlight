/**
 * What a dependency bot's pull request proposes, read from its title and its commit message as the
 * Rust crate `lunarlight-version` reads them: the package, the version it goes from where the
 * title says, and the version it goes to, and every package a message bumps. The shared vectors
 * of `vectors/version/bump/` and `vectors/version/message/` hold this package and the crate to one
 * answer; the crate's readers and order of versions are Rust's alone.
 *
 * - {@link readBumps}: every package a bot's commit message bumps, from its text and from the
 *   metadata block Dependabot appends, each update saying which of the two says it, and how many
 *   it leaves out; {@link bumpsComplete} says whether it holds them all, and {@link semverStep}
 *   reads the step an update's `update-type` names.
 * - {@link readBump}: Dependabot's, Renovate's, Snyk's and the other bots' title forms, a
 *   Renovate manager's topic words left out of the package, and `undefined` for a title that is no
 *   bot's, never an error; a configuration's own patterns read before them.
 * - {@link BumpPattern}: a pattern a configuration writes for a bot's title, `{package}`, `{from}`
 *   and `{to}` taken out of a whole title, refused with a {@link PatternError} that names what is
 *   wrong.
 * - {@link bumpSize}: how far a bump moves its package, read as plain numbers where the scheme of
 *   its versions is not known.
 */

export { type Bump, MOST_TITLE_BYTES, readBump } from './bump.ts';
export {
    type Bumps,
    bumpsComplete,
    type Evidence,
    MOST_FIELD_BYTES,
    MOST_MESSAGE_BYTES,
    MOST_UPDATES,
    readBumps,
    type SemverStep,
    semverStep,
    type Update,
} from './message.ts';
export {
    BumpPattern,
    bumpSize,
    MOST_PATTERN_BYTES,
    PatternError,
    type PatternKind,
    type Size,
} from './pattern.ts';
