/**
 * A repository's files, for the packages of the forge's families of calls, which name them as the
 * core does: it is no entry for an application, and what it holds may change with the core.
 *
 * `checkedPath` and `pathSegments` take a file's path as the core does, `percentForm` writes a value
 * as a form does, and `utf8` a text as its bytes; `GITHUB_RAW` asks GitHub for a file's bytes alone,
 * and `HEAD` names GitLab's default branch. A commit of files is written as the core writes one:
 * `checkedChange` holds a change to what a forge takes, `whole` is the one request of a change a
 * forge takes whole, `blobRequest` makes a blob of a file through GitHub's Git data API, which a
 * tree names in the mode `PLAIN`, `shaOf` reads the sha of what GitHub made and `committed` the
 * commit a forge made, and `HEADS` is what a branch's reference starts with. `branchNamed` holds a
 * branch to be made to the names git gives a branch.
 */

export { utf8 } from '@nightworksio/lunarlight-bytes';
export { percentForm } from '@nightworksio/lunarlight-http';

export { HEADS } from '../branch.ts';
export { branchNamed } from '../names.ts';
export {
    GITHUB_RAW,
    HEAD,
    PLAIN,
    blobRequest,
    checkedChange,
    checkedPath,
    committed,
    pathSegments,
    shaOf,
    whole,
} from '../files.ts';
