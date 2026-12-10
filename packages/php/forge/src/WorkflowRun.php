<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Read;
use Lunarlight\Json\Node;
use SensitiveParameter;

/**
 * A CI run, as any of the forges describes it: a GitHub Actions workflow run, a GitLab pipeline, a Forgejo
 * Actions run.
 */
final readonly class WorkflowRun
{
    /** The event GitHub and Gitea name a workflow run's by, whose payload is GitHub's shape. */
    private const string WORKFLOW_RUN = 'workflow_run';

    /** What GitHub and Gitea write of a workflow run that is read. */
    private const array HUB = [
        'id', 'name', 'run_number', 'run_attempt', 'event', 'status', 'conclusion', 'head_branch', 'head_sha',
        'html_url', 'display_title',
    ];

    /** What GitLab's hook writes of a pipeline that is read. */
    private const array PIPELINE = ['id', 'iid', 'name', 'ref', 'sha', 'status', 'source', 'url'];

    /** What Forgejo writes of a run that is read. */
    private const array FORGEJO = [
        'id', 'index_in_repo', 'workflow_id', 'title', 'status', 'event', 'prettyref', 'commit_sha', 'html_url',
        'repository',
    ];

    private function __construct(
        #[SensitiveParameter]
        private string $repository,
        private int $id,
        private ?int $number,
        private ?int $attempt,
        #[SensitiveParameter]
        private ?string $workflow,
        #[SensitiveParameter]
        private ?string $event,
        #[SensitiveParameter]
        private ?string $reference,
        #[SensitiveParameter]
        private ?string $sha,
        private CheckState $state,
        #[SensitiveParameter]
        private string $said,
        #[SensitiveParameter]
        private ?string $url,
        #[SensitiveParameter]
        private ?string $title,
    ) {}

    /**
     * The run event `forge` sent as `node`, named `name`.
     *
     * @internal
     */
    public static function read(Forge $forge, string $name, Node $node): self
    {
        if ($forge === Forge::GitLab) {
            $members = Read::members($node, ['object_attributes', 'project']);
            $pipeline = Read::members(Read::needed($members, 'object_attributes'), self::PIPELINE);
            $status = Read::text($pipeline, 'status');

            return new self(
                Read::project($members),
                Read::number($pipeline, 'id'),
                Read::maybeNumber($pipeline, 'iid'),
                null,
                Read::maybeText($pipeline, 'name'),
                Read::maybeText($pipeline, 'source'),
                Read::maybeText($pipeline, 'ref'),
                Read::maybeText($pipeline, 'sha'),
                Check::stateFrom(Forge::GitLab, $status, false),
                $status,
                Read::maybeText($pipeline, 'url'),
                null,
            );
        }
        if ($forge === Forge::Forgejo && $name !== self::WORKFLOW_RUN) {
            $run = Read::members(Read::needed(Read::members($node, ['run']), 'run'), self::FORGEJO);
            $status = Read::text($run, 'status');

            return new self(
                Read::repository($run),
                Read::number($run, 'id'),
                Read::maybeNumber($run, 'index_in_repo'),
                null,
                Read::maybeText($run, 'workflow_id'),
                Read::maybeText($run, 'event'),
                Read::maybeText($run, 'prettyref'),
                Read::maybeText($run, 'commit_sha'),
                self::forgejoState($status),
                $status,
                Read::maybeText($run, 'html_url'),
                Read::maybeText($run, 'title'),
            );
        }
        $members = Read::members($node, ['workflow_run', 'workflow', 'repository']);
        $run = Read::members(Read::needed($members, 'workflow_run'), self::HUB);
        $status = Read::text($run, 'status');
        $conclusion = Read::maybeText($run, 'conclusion');
        $workflow = Read::maybe($members, 'workflow');
        $workflow = $workflow === null ? null : Read::maybeText(Read::members($workflow, ['name']), 'name');
        $named = Read::maybeText($run, 'name') ?? $workflow;

        return new self(
            Read::repository($members),
            Read::number($run, 'id'),
            Read::maybeNumber($run, 'run_number'),
            Read::maybeNumber($run, 'run_attempt'),
            $named,
            Read::maybeText($run, 'event'),
            Read::maybeText($run, 'head_branch'),
            Read::maybeText($run, 'head_sha'),
            Check::runState($status, $conclusion),
            $conclusion ?? $status,
            Read::maybeText($run, 'html_url'),
            Read::maybeText($run, 'display_title'),
        );
    }

    /** Where a Forgejo run whose status is `status` stands. */
    private static function forgejoState(
        #[SensitiveParameter]
        string $status,
    ): CheckState {
        return match ($status) {
            'success', 'skipped' => CheckState::Passed,
            'failure', 'cancelled' => CheckState::Failed,
            default => CheckState::Pending,
        };
    }

    /** The full path of the repository it ran in. */
    public function repository(): string
    {
        return $this->repository;
    }

    /** Its id on the forge. */
    public function id(): int
    {
        return $this->id;
    }

    /**
     * Its number in the repository, where the forge counts them: GitHub's `run_number`, GitLab's `iid`,
     * Forgejo's `index_in_repo`.
     */
    public function number(): ?int
    {
        return $this->number;
    }

    /** Which attempt it is, on GitHub, which runs one again under the same id. */
    public function attempt(): ?int
    {
        return $this->attempt;
    }

    /**
     * The workflow it ran, where the forge names it: GitHub's name of it, a GitLab pipeline's name,
     * Forgejo's file of it.
     */
    public function workflow(): ?string
    {
        return $this->workflow;
    }

    /** What started it, as the forge names that: `push`, `pull_request`, GitLab's `merge_request_event`. */
    public function event(): ?string
    {
        return $this->event;
    }

    /** The branch or tag it ran on, by its name. */
    public function reference(): ?string
    {
        return $this->reference;
    }

    /** The commit it ran on. */
    public function sha(): ?string
    {
        return $this->sha;
    }

    /** Where it stands, read as a check's state is: pending until it is done, then passed or failed. */
    public function state(): CheckState
    {
        return $this->state;
    }

    /**
     * The forge's own word for where it stands, which {@see WorkflowRun::state()} reads: GitHub's
     * conclusion, or its status before it has one; a pipeline's or a Forgejo run's status.
     */
    public function said(): string
    {
        return $this->said;
    }

    /** Its web page, where the forge names one. */
    public function url(): ?string
    {
        return $this->url;
    }

    /** Its title, where the forge gives one: GitHub's `display_title`, Forgejo's `title`. */
    public function title(): ?string
    {
        return $this->title;
    }
}
