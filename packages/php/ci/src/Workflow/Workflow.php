<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Workflow;

use Lunarlight\Yaml\Options;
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
        [$document, $reading] = Reading::of($text, $options);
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
            if ($job->uses !== null) {
                $found[] = $job->uses;
            }
            foreach ($job->steps as $step) {
                if ($step->uses !== null) {
                    $found[] = $step->uses;
                }
            }
        }

        return $found;
    }

    /** @return array{name: ?string, triggers: int, jobs: int} */
    public function __debugInfo(): array
    {
        return ['name' => $this->name, 'triggers' => \count($this->triggers), 'jobs' => \count($this->jobs)];
    }
}
