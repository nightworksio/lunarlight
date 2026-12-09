<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Workflow;

use Lunarlight\Yaml\Mapping;
use Lunarlight\Yaml\Node;
use Lunarlight\Yaml\Options;
use Lunarlight\Yaml\Sequence;
use Lunarlight\Yaml\Yaml;
use Lunarlight\Yaml\YamlError;
use SensitiveParameter;

/**
 * A GitHub Actions workflow file, read through the `yaml` package as the Rust crate `lunarlight-ci`
 * reads it, held to the same vectors: its triggers, its permissions, and its jobs with each step's
 * `uses:`. Forgejo's and Gitea's workflows are written the same way, and read the same.
 *
 * A workflow is a stranger's YAML, so it is read within the bounds the caller hands, and each anchor
 * is the value it names. An expression, `${{ … }}`, is kept as the text it is written as and never
 * evaluated. A key the reader has no use for is passed over; a key it reads is held to the shape the
 * runner takes it in. Every `uses:` keeps the line it is on, for a check, such as whether each
 * action is pinned to a full commit, to name.
 */
final readonly class Workflow
{
    /**
     * @param list<Trigger> $triggers
     * @param list<Job> $jobs
     */
    private function __construct(
        /** Its `name`, as written. */
        public ?string $name,
        /** What runs it, in the order its `on` names them. */
        #[SensitiveParameter]
        public array $triggers,
        /** The permissions every job is given unless it names its own. */
        public ?Permissions $permissions,
        /** Its jobs, in the order they are written. */
        #[SensitiveParameter]
        public array $jobs,
        /** The text read, to tell the line a byte is on. */
        #[SensitiveParameter]
        private string $text = '',
    ) {}

    /**
     * The workflow `text` holds, read within `options`.
     *
     * @throws WorkflowError the kind the `yaml` package refuses the text with, a merge key among
     *                       them; or `shape` where the workflow, a job or a step is not a mapping,
     *                       or a value it reads is not in the shape a runner takes. Each names its line.
     */
    public static function read(#[SensitiveParameter] string $text, Options $options = new Options()): self
    {
        try {
            $document = Yaml::read($text, $options);
        } catch (YamlError $error) {
            throw new WorkflowError($error->kind, $error->textLine, $error);
        }
        $reading = new self(null, [], null, [], $text);
        $top = $reading->mapping($document->root());
        $jobs = [];
        $listed = $top->get('jobs');
        if ($listed !== null) {
            foreach ($reading->mapping($listed)->members() as [$id, $job]) {
                $jobs[] = $reading->job($id->name(), $id->at, $job);
            }
        }
        $on = $top->get('on');

        return new self(
            $reading->text($top->get('name')),
            $on === null ? [] : $reading->triggers($on),
            $reading->permissions($top->get('permissions')),
            $jobs,
        );
    }

    /**
     * Every `uses:` of it, in the order they are written: each job's that calls a reusable
     * workflow, and each step's.
     *
     * @return list<Used>
     */
    public function uses(): array
    {
        $found = [];
        foreach ($this->jobs as $job) {
            $found = [...$found, ...($job->uses === null ? [] : [$job->uses])];
            foreach ($job->steps as $step) {
                $found = [...$found, ...($step->uses === null ? [] : [$step->uses])];
            }
        }

        return $found;
    }

    /** @return array{name: ?string, triggers: int, jobs: int} */
    public function __debugInfo(): array
    {
        return ['name' => $this->name, 'triggers' => \count($this->triggers), 'jobs' => \count($this->jobs)];
    }

    /** The line the byte `at` is on, from one: a line ends at `\n`, `\r\n` or `\r`, as YAML's do. */
    private function line(int $at): int
    {
        $before = substr($this->text, 0, $at);

        return 1 + substr_count($before, "\n") + substr_count($before, "\r") - substr_count($before, "\r\n");
    }

    private function shape(Node $node): WorkflowError
    {
        return new WorkflowError(WorkflowError::SHAPE, $this->line($node->at));
    }

    private function mapping(Node $node): Mapping
    {
        $value = $node->value();

        return $value instanceof Mapping ? $value : throw $this->shape($node);
    }

    /** A scalar a runner reads as text: text as it is, a boolean and an integer as the core schema writes them. */
    private function scalar(Node $node): string
    {
        $value = $node->value();

        return match (true) {
            \is_string($value) => $value,
            \is_bool($value) => $value ? 'true' : 'false',
            \is_int($value) => (string) $value,
            default => throw $this->shape($node),
        };
    }

    private function text(?Node $node): ?string
    {
        return $node === null ? null : $this->scalar($node);
    }

    /**
     * A scalar, or a sequence of them: what `needs` and a filter take.
     *
     * @return list<string>
     */
    private function texts(Node $node): array
    {
        $value = $node->value();

        return $value instanceof Sequence
            ? array_map($this->scalar(...), $value->items())
            : [$this->scalar($node)];
    }

    /**
     * `on`: an event, a list of them, or a mapping of each to its filters.
     *
     * @return list<Trigger>
     */
    private function triggers(Node $on): array
    {
        $events = $on->value();
        $triggers = [];
        if (!$events instanceof Mapping) {
            foreach ($this->texts($on) as $event) {
                $triggers[] = new Trigger($event);
            }

            return $triggers;
        }
        foreach ($events->members() as [$event, $filters]) {
            $triggers[] = new Trigger($event->name(), $this->filters($filters));
        }

        return $triggers;
    }

    /**
     * An event's filters: nothing, or a mapping of each to its values. A schedule is a list of
     * mappings, each with its `cron`.
     *
     * @return list<array{string, list<string>}>
     */
    private function filters(Node $node): array
    {
        $value = $node->value();
        if ($value === null) {
            return [];
        }
        if ($value instanceof Sequence) {
            $crons = array_map(function (Node $entry): string {
                $cron = $this->mapping($entry)->get('cron');

                return $cron === null ? throw $this->shape($entry) : $this->scalar($cron);
            }, $value->items());

            return [['cron', $crons]];
        }
        if (!$value instanceof Mapping) {
            throw $this->shape($node);
        }
        $filters = [];
        foreach ($value->members() as [$key, $values]) {
            if (!$values->value() instanceof Mapping) {
                $filters[] = [$key->name(), $this->texts($values)];
            }
        }

        return $filters;
    }

    private function permissions(?Node $node): ?Permissions
    {
        if ($node === null) {
            return null;
        }
        $value = $node->value();
        if ($value === 'read-all' || $value === 'write-all') {
            return new Permissions($value);
        }
        if (!$value instanceof Mapping) {
            throw $this->shape($node);
        }
        $scopes = [];
        foreach ($value->members() as [$scope, $access]) {
            $named = $access->value();
            $scopes[] = [
                $scope->name(),
                (\is_string($named) ? Access::tryFrom($named) : null) ?? throw $this->shape($access),
            ];
        }

        return new Permissions(null, $scopes);
    }

    private function used(?Node $node): ?Used
    {
        if ($node === null) {
            return null;
        }
        $text = $node->value();
        if (!\is_string($text)) {
            throw $this->shape($node);
        }
        try {
            $uses = Uses::read($text);
        } catch (UsesError $error) {
            $uses = $error;
        }

        return new Used($text, $this->line($node->at), $uses);
    }

    private function job(#[SensitiveParameter] string $id, int $at, Node $node): Job
    {
        $job = $this->mapping($node);
        $steps = [];
        $listed = $job->get('steps');
        if ($listed !== null) {
            $items = $listed->value();
            if (!$items instanceof Sequence) {
                throw $this->shape($listed);
            }
            $steps = array_map($this->step(...), $items->items());
        }
        $needs = $job->get('needs');

        return new Job(
            $id,
            $this->line($at),
            $this->text($job->get('name')),
            $this->text($job->get('if')),
            $needs === null ? [] : $this->texts($needs),
            $this->permissions($job->get('permissions')),
            $this->used($job->get('uses')),
            $steps,
        );
    }

    private function step(Node $node): Step
    {
        $step = $this->mapping($node);

        return new Step(
            $this->line($node->at),
            $this->text($step->get('id')),
            $this->text($step->get('name')),
            $this->text($step->get('if')),
            $this->used($step->get('uses')),
            $this->text($step->get('run')),
        );
    }
}
