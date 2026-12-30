/**
 * How a signed token is read, for a package that checks a token of its own kind beside an ID token,
 * as the webhook package checks Google's pushed token and the Bot Framework's: it is no entry for an
 * application, and what it holds may change with this package.
 *
 * `setOf` reads an issuer's keys, `read` a token within its bound, `asked` what `crypto` refuses of
 * it as a `Refused` of this package, and `signed` checks its signature; `held`, `field` and
 * `time` read its claims, and `uniqueValue` and `uniqueTree` JSON in which no object names a key
 * twice. `instant`, `secondAt`, `nearest` and `writtenAt` read a time as the Rust crate's clock
 * names it, and `tokenOf` makes the `IdToken` of a token a module checked. Each refusal is
 * this package's, which a package that answers with its own turns into its own.
 */

export { instant, nearest, secondAt, writtenAt } from './clock.ts';
export { asked, field, held, read, setOf, signed, time } from './read.ts';
export { uniqueTree, uniqueValue } from './unique.ts';
export { type Checked, tokenOf } from './wasm.ts';
