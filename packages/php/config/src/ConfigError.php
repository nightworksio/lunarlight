<?php

declare(strict_types=1);

namespace Lunarlight\Config;

use Lunarlight\Yaml\YamlError;
use RuntimeException;
use SensitiveParameter;

/**
 * Why a file was not read or not changed, and, where the file is the reason, where. It never quotes
 * the file or what was to be written: a file of settings holds credentials, and an error is the
 * thing most often printed.
 */
final class ConfigError extends RuntimeException
{
    /**
     * Its reason's name, the word a vector expects, the same in every language. A refusal of the
     * YAML is named as the yaml package names it.
     */
    public readonly string $kind;

    /** The byte it is at, where the file is the reason: where it passes a bound, or what YAML names. */
    public readonly ?int $at;

    /** The line that byte is on, from 1. It is not `line`, which every exception has as a line of PHP. */
    public readonly ?int $textLine;

    /** @internal */
    public function __construct(
        public readonly Reason $reason,
        #[SensitiveParameter]
        ?string $text = null,
        ?int $at = null,
        /** The bound the file passed, for `too_large` and `too_many_lines`. */
        public readonly ?int $limit = null,
        ?YamlError $yaml = null,
    ) {
        if ($yaml !== null) {
            [$this->kind, $this->at, $this->textLine] = [$yaml->kind, $yaml->at, $yaml->textLine];
            parent::__construct($yaml->getMessage(), 0, $yaml);

            return;
        }
        $this->kind = $reason->value;
        $this->at = $at;
        $this->textLine = $text === null || $at === null ? null : 1 + substr_count(substr($text, 0, $at), "\n");
        $says = $reason->says($limit);
        parent::__construct($this->textLine === null ? $says : "line {$this->textLine}: {$says}");
    }

    /** The refusal of the YAML, by the yaml package's reason, at its byte and line. */
    public static function yaml(YamlError $error): self
    {
        return new self(Reason::Yaml, yaml: $error);
    }
}
