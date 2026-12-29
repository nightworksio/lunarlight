/**
 * GitHub's, GitLab's and Forgejo's webhook deliveries, read as the Rust crate `lunarlight-forge`
 * reads them, answering the shared vectors of `vectors/forge/event/` alike.
 *
 * {@link Delivery} is a webhook delivery as its headers name it, the forge that sent it and its
 * event: by `X-Forgejo-Event`, `X-Gitea-Event`, `X-Gitlab-Event` and `X-GitHub-Event` in that order,
 * as Forgejo and Gitea send GitHub's header too, each event one of {@link EVENT_KINDS}. Its body is
 * read into one model, a {@link Push} with its {@link PushedCommit}s, the paths they changed and
 * whether the forge cut them short, as GitHub, which lists at most {@link GITHUB_PUSHED}, may; a
 * {@link ReleaseEvent}, a {@link PullEvent}, a {@link WorkflowRun} or an {@link IssueEvent}, each
 * action read into one of {@link RELEASE_ACTIONS}, {@link PULL_ACTIONS} or {@link ISSUE_ACTIONS}
 * with the forge's own word kept beside it; all within {@link EventLimits}, at most
 * {@link MOST_EVENT_BYTES} and {@link MOST_PUSHED} commits unless it says otherwise. Each item it
 * holds is the core's `Commit`, `Release`, `PullRequest` or `Issue`, its `source` the core's
 * `RepositoryInfo`, what the forge says of its repository, and a refusal its `ForgeError`. What an
 * owner's repositories came to on GitHub and Forgejo is a {@link CreateEvent}, a
 * {@link PackageEvent}, a {@link RepositoryEvent} or an {@link InstallationRepositoriesEvent}.
 *
 * What is done to a repository's code and its plans is a {@link MilestoneEvent}, a
 * {@link DeploymentEvent}, an {@link AlertEvent}, a {@link CheckEvent}, a {@link CheckSuiteEvent},
 * a {@link ReviewEvent}, a {@link CommentEvent} or a {@link MergeGroupEvent}, each with who did it,
 * the forge's own word for it, and the core's item.
 *
 * Whether the delivery came from the forge is the `webhook` package's to verify, by the scheme of
 * the forge the headers name, before its body is read.
 */

export {
    EVENT_KINDS,
    GITHUB_PUSHED,
    MOST_EVENT_BYTES,
    MOST_PUSHED,
    RELEASE_ACTIONS,
    Delivery,
    type Event,
    type EventKind,
    EventLimits,
    Push,
    PushedCommit,
    type ReleaseAction,
    ReleaseEvent,
} from './event.ts';
export { ALERT_ACTIONS, type AlertAction, AlertEvent } from './alert-event.ts';
export { CheckEvent, CheckSuiteEvent } from './check-event.ts';
export {
    COMMENT_ACTIONS,
    COMMENT_ONS,
    type CommentAction,
    CommentEvent,
    type CommentOn,
} from './comment-event.ts';
export { DeploymentEvent } from './deployment-event.ts';
export { ISSUE_ACTIONS, type IssueAction, IssueEvent } from './issue-event.ts';
export {
    CreateEvent,
    InstallationRepositoriesEvent,
    PackageEvent,
    RepositoryEvent,
} from './owner-event.ts';
export { MergeGroupEvent } from './merge-group-event.ts';
export { MILESTONE_ACTIONS, type MilestoneAction, MilestoneEvent } from './milestone-event.ts';
export { PULL_ACTIONS, type PullAction, PullEvent } from './pull-event.ts';
export { REVIEW_ACTIONS, type ReviewAction, ReviewEvent } from './review-event.ts';
export { WorkflowRun } from './run.ts';
