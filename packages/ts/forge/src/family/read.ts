/**
 * The readers of an answer's JSON, for the packages of the forge's families of calls, which read
 * as the core does: it is no entry for an application, and what it holds may change with the core.
 *
 * `root`, `members`, `text`, `maybeText`, `number`, `at`, `flag` and the rest read a body as the
 * Rust crate does, a member written twice refused and whatever is not as it is read `malformed`;
 * `permissions` reads the permissions an app is granted or asks for, `day` a day written
 * `YYYY-MM-DD`, `visibilityNamed` and `visibilityFlagged` who may see something, `hubInfo` and
 * `labInfo` a repository described beside something else, `propertiesOf` its custom properties, and
 * `hubRead` each member of a pull request as GitHub and Forgejo write one, each as the core reads
 * its own. `byBytes` orders names as the Rust crate orders them, by their UTF-8.
 */

export { byBytes } from '@nightworksio/lunarlight-shared';

export * from '../read.ts';
export { hubInfo, labInfo } from '../info.ts';
export { propertiesOf } from '../properties.ts';
export { permissions } from '../permissions.ts';
export { day } from '../milestone.ts';
export { flagged as visibilityFlagged, named as visibilityNamed } from '../owned.ts';
export { type HubRead, hubRead } from '../pull.ts';
