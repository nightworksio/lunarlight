/**
 * What a dependency bot's pull request proposes, read from its title and its commit message as the
 * Rust crate `lunarlight-version` reads them: the package, the version it goes from where the
 * title says, and the version it goes to, and every package a message bumps. The shared vectors
 * of `vectors/version/bump/` and `vectors/version/message/` hold this package and the crate to one
 * answer; the crate's readers and order of versions are Rust's alone.
 *
 * - {@link readBumps}: every package a bot's commit message bumps, from its text and from the
 *   metadata block Dependabot appends, each update saying which of the two says it.
 * - {@link readBump}: Dependabot's, Renovate's, Snyk's and the other bots' title forms, a
 *   Renovate manager's topic words left out of the package, and `undefined` for a title that is no
 *   bot's, never an error.
 */

export { type Bump, MOST_TITLE_BYTES, readBump } from './bump.ts';
export {
    type Bumps,
    type Evidence,
    MOST_FIELD_BYTES,
    MOST_MESSAGE_BYTES,
    MOST_UPDATES,
    readBumps,
    type Update,
} from './message.ts';
