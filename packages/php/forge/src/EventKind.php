<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

/** Which of the events read here a webhook delivery is, by its name in every language. */
enum EventKind: string
{
    /**
     * Commits or a tag pushed, or a branch or a tag made or removed by a push: GitHub's, Forgejo's
     * and Gitea's `push`, and GitLab's `Push Hook` and `Tag Push Hook` alike, the reference telling
     * a branch from a tag.
     */
    case Push = 'push';
    /** A release published, edited or deleted: `release`, and GitLab's `Release Hook`. */
    case Release = 'release';
    /** A pull request opened, pushed to, closed or merged: `pull_request`, and GitLab's `Merge Request Hook`. */
    case PullRequest = 'pull_request';
    /**
     * A CI run requested, started or ended: GitHub's and Gitea's `workflow_run`, Forgejo's
     * `workflow_run_*` and `action_run_*`, and GitLab's `Pipeline Hook`.
     */
    case WorkflowRun = 'workflow_run';
    /** Any other event, which is not read. */
    case Other = 'other';

    /**
     * What a forge's event names say Forgejo's workflow runs by, before the run's status, such as
     * `workflow_run_failure`: one name for each status in newer releases, and one for each way a
     * run ends in older ones.
     */
    private const array FORGEJO_RUNS = ['workflow_run_', 'action_run_'];

    /** The kind of the event `forge` names `name`. */
    public static function named(Forge $forge, string $name): self
    {
        if ($forge === Forge::GitLab) {
            return match ($name) {
                'Push Hook', 'Tag Push Hook' => self::Push,
                'Release Hook' => self::Release,
                'Merge Request Hook' => self::PullRequest,
                'Pipeline Hook' => self::WorkflowRun,
                default => self::Other,
            };
        }

        return match (true) {
            \in_array($name, ['push', 'release', 'pull_request', 'workflow_run'], true) => self::from($name),
            $forge === Forge::Forgejo && self::forgejoRun($name) => self::WorkflowRun,
            default => self::Other,
        };
    }

    /** Whether Forgejo names a run's event `name`: one of its prefixes followed by a status. */
    private static function forgejoRun(string $name): bool
    {
        return array_any(
            self::FORGEJO_RUNS,
            static fn(string $prefix): bool => str_starts_with($name, $prefix) && \strlen($name) > \strlen($prefix),
        );
    }
}
