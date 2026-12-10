<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Workflow;

use Lunarlight\Yaml\Options;
use SensitiveParameter;

/**
 * An action's metadata file, `action.yml`, read as the Rust crate's `ActionFile` reads it: its
 * name, what it runs on, and for a composite action, its steps. A composite action runs its steps
 * as a job does, so every `uses:` of one is as much the repository's as a workflow's, and a pin
 * check reads both.
 */
final readonly class ActionFile
{
    /** @param list<Step> $steps */
    private function __construct(
        /** Its `name`, as written. */
        public ?string $name,
        /** What it runs on, as its `runs.using` says: `composite`, `docker`, or a version of Node. */
        #[SensitiveParameter]
        public ?string $using,
        /** Its steps, in order: a composite action's. */
        #[SensitiveParameter]
        public array $steps,
    ) {}

    /**
     * The action `text` holds, read within `options`, as {@see Workflow::read()} reads a workflow.
     *
     * @throws WorkflowError as {@see Workflow::read()} refuses a workflow, and `shape` where the
     *                       file has no `runs` mapping, which every action has
     */
    public static function read(#[SensitiveParameter] string $text, Options $options = new Options()): self
    {
        [$document, $reading] = Reading::of($text, $options);
        $root = $document->root();
        $top = $reading->mapping($root);
        $runs = $reading->mapping($top->get('runs') ?? throw $reading->shape($root));

        return new self(
            $reading->text($top->get('name')),
            $reading->text($runs->get('using')),
            $reading->steps($runs->get('steps')),
        );
    }

    /**
     * Every `uses:` of its steps, in the order they are written.
     *
     * @return list<Used>
     */
    public function uses(): array
    {
        $found = [];
        foreach ($this->steps as $step) {
            if ($step->uses !== null) {
                $found[] = $step->uses;
            }
        }

        return $found;
    }

    /** @return array{name: ?string, using: ?string, steps: int} */
    public function __debugInfo(): array
    {
        return ['name' => $this->name, 'using' => $this->using, 'steps' => \count($this->steps)];
    }
}
