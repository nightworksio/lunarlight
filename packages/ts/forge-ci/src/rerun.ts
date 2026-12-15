// A run, its failed jobs or one job started again, each an `Acting` that reads only whether the
// forge did it.

import { Acting, ForgeError, type Repository } from '@nightworksio/lunarlight-forge';
import { numbered } from '@nightworksio/lunarlight-forge/family/ask';

/** The flow that posts to `tail` below `repository`, with no body, as a rerun is asked for. */
function act(repository: Repository, tail: string): Acting {
    const request = repository.api().request('POST', repository.url() + tail);
    return new Acting(repository.forge(), request);
}

/**
 * The flow that starts every job of the run `id` of `repository` again: GitHub's workflow run, or
 * Forgejo's, once it has ended.
 *
 * @throws {ForgeError} `unsupported` on GitLab, which starts a pipeline's failed and cancelled jobs
 *   again but not those that passed, as {@link rerunFailed} asks, and `bad_name` where `id` is no
 *   whole number of none or more up to `MOST_NUMBER`
 */
export function rerun(repository: Repository, id: number): Acting {
    const named = numbered(id);
    if (repository.forge() === 'gitlab') {
        throw new ForgeError('unsupported');
    }
    return act(repository, `/actions/runs/${named}/rerun`);
}

/**
 * The flow that starts the jobs of the run `id` of `repository` that failed again, with the jobs
 * that depend on them: GitHub's `rerun-failed-jobs`, and GitLab's retry of a pipeline, which starts
 * its cancelled jobs again too.
 *
 * @throws {ForgeError} `unsupported` on Forgejo, which starts a whole run again or one job, and
 *   `bad_name` where `id` is no whole number of none or more up to `MOST_NUMBER`
 */
export function rerunFailed(repository: Repository, id: number): Acting {
    const named = numbered(id);
    const forge = repository.forge();
    if (forge === 'forgejo') {
        throw new ForgeError('unsupported');
    }
    return act(
        repository,
        forge === 'gitlab'
            ? `/pipelines/${named}/retry`
            : `/actions/runs/${named}/rerun-failed-jobs`,
    );
}

/**
 * The flow that starts the job `id` of `repository` again, with the jobs that depend on it on
 * GitHub and Forgejo: a job is named by its id in the repository on each, as GitHub's
 * `actions/jobs/{id}/rerun`, GitLab's `jobs/{id}/retry` and Forgejo's `actions/jobs/{id}/rerun`
 * name it. A Gitea names a job below its run, and answers this one as not there.
 *
 * @throws {ForgeError} `bad_name` where `id` is no whole number of none or more up to
 *   `MOST_NUMBER`
 */
export function rerunJob(repository: Repository, id: number): Acting {
    const named = numbered(id);
    return act(
        repository,
        repository.forge() === 'gitlab' ? `/jobs/${named}/retry` : `/actions/jobs/${named}/rerun`,
    );
}
