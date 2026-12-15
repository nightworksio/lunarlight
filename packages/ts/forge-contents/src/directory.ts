// The entries of one directory of a repository, each with its size where the forge says.

import type { Entry, Listing, Repository } from '@nightworksio/lunarlight-forge';
import { entries } from '@nightworksio/lunarlight-forge/family';

/**
 * The flow that lists the entries of the directory at `path` of `repository`, or of its root where
 * it names none, at `reference`, a branch, a tag or a commit: those of that directory alone, each
 * with its `Entry.size` where the forge says, so a caller that reads a few files of a large
 * repository need not list it whole as `Repository.tree` does.
 *
 * @throws {ForgeError} `bad_name` where `reference` is empty, `.` or `..`, or longer than is read,
 *   and `bad_path` where `path` is not a path
 */
export function directory(
    repository: Repository,
    reference: string,
    path?: string,
): Listing<Entry> {
    return entries(repository, reference, path, false);
}
