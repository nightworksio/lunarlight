/**
 * What a dependency bot's pull request proposes, read from its title as the Rust crate
 * `lunarlight-version` reads it: the package, the version it goes from where the title says, and
 * the version it goes to. The shared vectors of `vectors/version/bump/` hold this package and the
 * crate to one answer; the crate's readers and order of versions are Rust's alone.
 *
 * - {@link readBump}: Dependabot's, Renovate's, Snyk's and the other bots' title forms, a
 *   Renovate manager's topic words left out of the package, and `undefined` for a title that is no
 *   bot's, never an error.
 */

export { type Bump, MOST_TITLE_BYTES, readBump } from './bump.ts';
