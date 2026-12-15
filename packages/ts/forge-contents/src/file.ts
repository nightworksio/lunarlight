// A file read at any reference, or on the default branch, with the `ETag` it was answered with.

import type { ReadFile, Repository } from '@nightworksio/lunarlight-forge';
import { fileAt as readAt } from '@nightworksio/lunarlight-forge/family';

/**
 * The flow that reads the file at `path` of `repository` at `reference`, a branch, a tag or a
 * commit, or on the default branch where it names none, with what a write names to replace it and
 * the `ETag` it was answered with: GitHub and Forgejo are asked with no reference, and GitLab,
 * which must be asked one, for its `HEAD`.
 *
 * @throws {ForgeError} `bad_path` where `path` is not a file's path, and `bad_name` where
 *   `reference` is empty or longer than is read
 */
export function fileAt(repository: Repository, path: string, reference?: string): ReadFile {
    return readAt(repository, path, reference);
}
