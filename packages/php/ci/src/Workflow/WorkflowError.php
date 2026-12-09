<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Workflow;

use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Problem;
use Lunarlight\Yaml\YamlError;
use RuntimeException;

/**
 * Why a workflow was not read, and the line it is on, as the Rust crate's `WorkflowError` says it:
 * `shape`, or the kind the `yaml` package refused the text with. It quotes nothing of the text.
 */
final class WorkflowError extends RuntimeException implements Explain
{
    /** What a value in no shape a runner reads is called. */
    public const string SHAPE = 'shape';

    /** @internal */
    public function __construct(
        /** Why, in `snake_case`: `shape`, or the name of the `yaml` package's reason. */
        public readonly string $kind,
        /** The line it is on, from one. */
        public readonly int $textLine,
        ?YamlError $yaml = null,
    ) {
        $said = $yaml === null
            ? 'a value is not in the shape a runner reads a workflow in'
            : $yaml->reason->says($yaml->limit);
        parent::__construct("line {$textLine}: {$said}", previous: $yaml);
    }

    public function explain(Code $code): Problem
    {
        return new Problem(
            $code,
            'A workflow could not be read.',
            'Nothing in it is checked.',
            $this->kind === self::SHAPE
                ? 'Write the value at that line in the shape the runner reads.'
                : 'Write the file as YAML within the bounds it is read in, with no merge key.',
        )->withDetail($this->getMessage());
    }
}
