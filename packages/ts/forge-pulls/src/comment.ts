// The comments on an issue or a pull request, listed whole: each with when it last changed, and
// GitLab's notes its system wrote of what was done kept among them and marked.

import {
    Comment,
    type Forge,
    Listing,
    type On,
    type Repository,
} from '@nightworksio/lunarlight-forge';
import { commentsAt, numbered } from '@nightworksio/lunarlight-forge/family/ask';
import { type End, pageSize } from '@nightworksio/lunarlight-forge/family/listing';
import { items, root } from '@nightworksio/lunarlight-forge/family/read';

/**
 * The comments one page of `forge`'s lists, oldest first, how many it lists, and where the
 * listing stands after it: Forgejo answers every comment in one page, as it pages none of them,
 * and so it is the last.
 */
function page(forge: Forge, body: string): readonly [readonly Comment[], number, End] {
    const notes = items(root(body)).map((node) => Comment.read(forge, node));
    return [notes, notes.length, forge === 'forgejo' ? 'last' : 'paged'];
}

/**
 * The flow that lists every comment `on` an issue or a pull request of `repository`, the oldest
 * first: GitHub's and Forgejo's comments, and GitLab's notes, those its system wrote of what was
 * done among them, each marked by `Comment.system`. Forgejo pages none of them.
 *
 * @throws {ForgeError} `bad_name` where the number is no whole number of none or more up to
 *   `MOST_NUMBER`
 */
export function comments(repository: Repository, on: On): Listing<Comment> {
    const size = String(pageSize(repository.api()));
    const tail = commentsAt(repository.forge(), on, numbered(on.number), size);
    return new Listing(repository.api(), repository.url() + tail, page);
}
