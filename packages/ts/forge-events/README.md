# @nightworksio/lunarlight-forge-events

GitHub's, GitLab's and Forgejo's webhook deliveries, read as
`@nightworksio/lunarlight-forge` reads the forges' answers.

A `Delivery` is named by its headers, `X-Forgejo-Event`, `X-Gitea-Event`,
`X-Gitlab-Event` and `X-GitHub-Event` in that order, as Forgejo and Gitea send
GitHub's header too.

Its body is read within `EventLimits` into one model: a `Push` with its
commits, the paths they changed and whether the forge cut them short, a
`ReleaseEvent`, a `PullEvent`, a `WorkflowRun` or an `IssueEvent`. Each action
is read into one with the forge's own word kept beside it, and each item is
the core's `Commit`, `Release`, `PullRequest` or `Issue`.

The `source` of each is the repository as the delivery describes it: its id,
its page, who may see it, its topics and the rest, and what the forge did not
say left unsaid.

What an owner's repositories came to is read too, where GitHub and Forgejo say
it: a branch or a tag made (`CreateEvent`), a package's version published
(`PackageEvent`), a repository made or changed (`RepositoryEvent`), and an app's
installation given repositories or losing them
(`InstallationRepositoriesEvent`).

What is done to a repository's code and its plans is read the same way: a
`MilestoneEvent`, a `DeploymentEvent`, an `AlertEvent`, a `CheckEvent`, a
`CheckSuiteEvent`, a `ReviewEvent`, a `CommentEvent` and a `MergeGroupEvent`,
each with who did it. A comment says whether it is `confidential`, and an
alert's secret is never read.

Whether a delivery came from its forge is `@nightworksio/lunarlight-webhook`'s
to verify, by the scheme of the forge the headers name, before its body is
read.

It reads every delivery as the Rust crate `lunarlight-forge` does, and the
shared vectors in `vectors/forge/event` hold both to that. It needs
`@nightworksio/lunarlight-forge`, `-json` and `-bytes`, and nothing of Node's:
it runs in a Worker as it does in Node.
