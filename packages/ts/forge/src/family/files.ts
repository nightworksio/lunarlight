/**
 * A repository's files, for the packages of the forge's families of calls, which name them as the
 * core does: it is no entry for an application, and what it holds may change with the core.
 *
 * `checkedPath` and `pathSegments` take a file's path as the core does, `percentForm` writes a value
 * as a form does, and `utf8` a text as its bytes; `GITHUB_RAW` asks GitHub for a file's bytes alone,
 * and `HEAD` names GitLab's default branch.
 */

export { utf8 } from '@nightworksio/lunarlight-bytes';
export { percentForm } from '@nightworksio/lunarlight-http';

export { GITHUB_RAW, HEAD, checkedPath, pathSegments } from '../files.ts';
