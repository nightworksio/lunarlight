<?php

declare(strict_types=1);

namespace Lunarlight\Config;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * Whose a file is, as its first line says: `ours`, with the rest of the file under the marked line,
 * `changed`, where the first line starts as the caller's does and the rest is not what its digest
 * says, or `unmarked`. The rest of a file of the caller's is held where no dump shows it.
 */
final readonly class Standing
{
    private SensitiveParameterValue $rest;

    private function __construct(
        /** `ours`, `changed` or `unmarked`. */
        #[SensitiveParameter]
        public string $standing,
        #[SensitiveParameter]
        ?string $rest = null,
    ) {
        $this->rest = new SensitiveParameterValue($rest);
    }

    /** @internal */
    public static function ours(#[SensitiveParameter] string $rest): self
    {
        return new self('ours', $rest);
    }

    /** @internal */
    public static function changed(): self
    {
        return new self('changed');
    }

    /** @internal */
    public static function unmarked(): self
    {
        return new self('unmarked');
    }

    /** The rest of a file of the caller's, under the marked line; null for any other. */
    public function rest(): ?string
    {
        /** @var ?string */
        return $this->rest->getValue();
    }

    /** @return array{standing: string, bytes: ?int} */
    public function __debugInfo(): array
    {
        $rest = $this->rest();

        return ['standing' => $this->standing, 'bytes' => $rest === null ? null : \strlen($rest)];
    }
}
