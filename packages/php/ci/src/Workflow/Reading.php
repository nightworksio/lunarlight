<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Workflow;

use Lunarlight\Yaml\Document;
use Lunarlight\Yaml\Mapping;
use Lunarlight\Yaml\Node;
use Lunarlight\Yaml\Options;
use Lunarlight\Yaml\Sequence;
use Lunarlight\Yaml\Yaml;
use Lunarlight\Yaml\YamlError;
use SensitiveParameter;

/**
 * A document read into the parts of a workflow or an action, each refusal at its line: what
 * {@see Workflow} and {@see ActionFile} read with, as the Rust crate's reader is one for both.
 *
 * @internal
 */
final readonly class Reading
{
    private function __construct(
        /** The text read, to tell the line a byte is on. */
        #[SensitiveParameter]
        private string $text,
    ) {}

    /**
     * The document `text` holds, read within `options`, and how its parts are read.
     *
     * @return array{Document, self}
     *
     * @throws WorkflowError the kind the `yaml` package refuses the text with
     */
    public static function of(#[SensitiveParameter] string $text, Options $options): array
    {
        try {
            return [Yaml::read($text, $options), new self($text)];
        } catch (YamlError $error) {
            throw new WorkflowError($error->kind, $error->textLine, $error);
        }
    }

    /** The line the byte `at` is on, from one: a line ends at `\n`, `\r\n` or `\r`, as YAML's do. */
    public function line(int $at): int
    {
        $before = substr($this->text, 0, $at);

        return 1 + substr_count($before, "\n") + substr_count($before, "\r") - substr_count($before, "\r\n");
    }

    public function shape(Node $node): WorkflowError
    {
        return new WorkflowError(WorkflowError::SHAPE, $this->line($node->at));
    }

    public function mapping(Node $node): Mapping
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

    public function text(?Node $node): ?string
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
    public function triggers(Node $on): array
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

    public function permissions(?Node $node): ?Permissions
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

    public function job(#[SensitiveParameter] string $id, int $at, Node $node): Job
    {
        $job = $this->mapping($node);
        $steps = $this->steps($job->get('steps'));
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
    /**
     * `steps`: nothing, or a list of steps.
     *
     * @return list<Step>
     */
    public function steps(?Node $node): array
    {
        if ($node === null) {
            return [];
        }
        $items = $node->value();

        return $items instanceof Sequence ? array_map($this->step(...), $items->items()) : throw $this->shape($node);
    }
}
