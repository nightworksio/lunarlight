/**
 * A repository's files, for the packages of the forge's families of calls, which name them as the
 * core does: it is no entry for an application, and what it holds may change with the core.
 *
 * `checkedPath` and `pathSegments` take a file's path as the core does, `percentForm` writes a
 * value as a form does, `utf8` a text as its bytes, and `same` tells two runs of bytes that are
 * one; `GITHUB_RAW` asks GitHub for a file's bytes alone, and `HEAD` names GitLab's default branch.
 * A commit of files is written as the core writes one: `checkedChange` holds a change to what a
 * forge takes, `whole` is the one request of a change a forge takes whole, `Ladder` writes one
 * through GitHub's Git data API, on a `Head` or with no history, and `committed` reads the commit a
 * forge made; `movedReference` moves a branch to a commit, and `HEADS` is what a branch's reference
 * starts with. `moveFrom` moves a GitHub branch from one commit alone, in the repository `standing`
 * finds in the answer to `readStanding`; `moveUnsaid` is why an answer does not say it moved, and
 * `moveSettled` what became of it by where the branch is. `branchNamed` holds a branch to be made to the names git gives a branch.
 */

export { same, utf8 } from '@nightworksio/lunarlight-shared';
export { percentForm } from '@nightworksio/lunarlight-http';

export { type Signed, checkedSigned, signedOnto, unnamed } from '../author.ts';
export { HEADS } from '../branch.ts';
export { branchNamed } from '../names.ts';
export {
    GITHUB_RAW,
    HEAD,
    type Head,
    Ladder,
    checkedChange,
    checkedPath,
    committed,
    movedReference,
    pathSegments,
    whole,
} from '../files.ts';
export { moveFrom, moveSettled, moveUnsaid, readStanding, standing } from '../moving.ts';
