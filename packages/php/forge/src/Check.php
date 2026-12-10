<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Read;
use SensitiveParameter;

/** One check of a commit. */
final readonly class Check
{
    /** The conclusions of a GitHub check run that do not stand in the way. */
    private const array PASSING_RUN = ['success', 'neutral', 'skipped'];

    private function __construct(
        #[SensitiveParameter]
        private string $name,
        private CheckKind $kind,
        private CheckState $state,
        #[SensitiveParameter]
        private string $said,
        #[SensitiveParameter]
        private ?string $url,
        #[SensitiveParameter]
        private ?string $description,
        private bool $allowedToFail,
    ) {}

    /**
     * The check runs one page of GitHub's lists, and how many it lists in all.
     *
     * @return array{list<self>, int}
     *
     * @internal
     */
    public static function runs(Forge $forge, #[SensitiveParameter] string $body): array
    {
        unset($forge);
        $runs = Read::items(Read::needed(Read::members(Read::root($body), ['check_runs']), 'check_runs'));
        $checks = [];
        foreach ($runs as $node) {
            $members = Read::members($node, ['name', 'status', 'conclusion', 'html_url', 'output']);
            $name = Read::text($members, 'name');
            $status = Read::text($members, 'status');
            $conclusion = Read::maybeText($members, 'conclusion');
            $url = Read::maybeText($members, 'html_url');
            $output = Read::maybe($members, 'output');
            $title = $output === null ? null : Read::maybeText(Read::members($output, ['title']), 'title');
            $state = self::runState($status, $conclusion);
            $checks[] = new self($name, CheckKind::Run, $state, $conclusion ?? $status, $url, $title, false);
        }

        return [$checks, \count($runs)];
    }

    /**
     * The statuses one page of `forge`'s lists of a commit's statuses lists, and how many it lists in
     * all: GitLab's commit statuses, GitHub's and Forgejo's combined status.
     *
     * @return array{list<self>, int}
     *
     * @internal
     */
    public static function statuses(Forge $forge, #[SensitiveParameter] string $body): array
    {
        $root = Read::root($body);
        $gitlab = $forge === Forge::GitLab;
        if ($gitlab) {
            $nodes = Read::items($root);
        } else {
            $statuses = Read::maybe(Read::members($root, ['statuses']), 'statuses');
            $nodes = $statuses === null ? [] : Read::items($statuses);
        }
        $checks = [];
        foreach ($nodes as $node) {
            $members = Read::members($node, $gitlab
                ? ['name', 'status', 'allow_failure', 'description', 'target_url']
                : ['context', 'state', 'status', 'description', 'target_url']);
            $name = Read::text($members, $gitlab ? 'name' : 'context');
            $said = Read::text($members, self::stateOf($forge, $members));
            $allowed = $gitlab && Read::flag($members, 'allow_failure');
            $description = Read::maybeText($members, 'description');
            $url = Read::maybeText($members, 'target_url');
            $checks[] = new self(
                $name,
                CheckKind::Status,
                self::stateFrom($forge, $said, $allowed),
                $said,
                $url,
                $description,
                $allowed,
            );
        }

        return [$checks, \count($nodes)];
    }

    /**
     * The state of a GitHub check run, or a workflow run, that is `status`, and `conclusion` where it
     * is done.
     *
     * @internal
     */
    public static function runState(
        #[SensitiveParameter]
        string $status,
        #[SensitiveParameter]
        ?string $conclusion,
    ): CheckState {
        return match (true) {
            $status !== 'completed' => CheckState::Pending,
            \in_array($conclusion, self::PASSING_RUN, true) => CheckState::Passed,
            default => CheckState::Failed,
        };
    }

    /** Its name: a check run's, a status's context, a GitLab job's name. A branch requires a check by this name. */
    public function name(): string
    {
        return $this->name;
    }

    /** Which kind of check it is. */
    public function kind(): CheckKind
    {
        return $this->kind;
    }

    /** Where it stands. */
    public function state(): CheckState
    {
        return $this->state;
    }

    /**
     * The forge's own word for where it stands, which {@see Check::state()} reads: a check run's
     * conclusion, or its status before it has one; a status's state.
     */
    public function said(): string
    {
        return $this->said;
    }

    /** Where its details are, where the forge names a page. */
    public function url(): ?string
    {
        return $this->url;
    }

    /** What it says of itself, where it says anything: a status's description, a check run's title. */
    public function description(): ?string
    {
        return $this->description;
    }

    /**
     * Whether it may fail without standing in the way, as a GitLab job that allows failure may; no
     * other forge has such a check.
     */
    public function allowedToFail(): bool
    {
        return $this->allowedToFail;
    }

    /**
     * The name of the member a status's state is written in: GitLab's and Forgejo's `status`,
     * GitHub's `state`, which Forgejo's is read by as well, as the Rust crate reads either.
     *
     * @param array<string, \Lunarlight\Json\Node> $members
     */
    private static function stateOf(Forge $forge, #[SensitiveParameter] array $members): string
    {
        if ($forge === Forge::GitLab) {
            return 'status';
        }
        $state = \array_key_exists('state', $members);
        $status = \array_key_exists('status', $members);

        return $state && $status ? throw Read::malformed() : ($status ? 'status' : 'state');
    }

    /**
     * The state of a status that `forge` says is `said`, which may fail where `allowed`.
     *
     * @internal
     */
    public static function stateFrom(Forge $forge, #[SensitiveParameter] string $said, bool $allowed): CheckState
    {
        $gitlab = $forge === Forge::GitLab;

        return match (true) {
            $said === 'success',
            $gitlab && $said === 'skipped',
            $forge === Forge::Forgejo && $said === 'warning',
            // A manual job that may fail is one a pipeline passes without.
            $gitlab && $said === 'manual' && $allowed => CheckState::Passed,
            $said === 'failure',
            $said === 'error',
            $gitlab && ($said === 'failed' || $said === 'canceled') => CheckState::Failed,
            default => CheckState::Pending,
        };
    }
}
