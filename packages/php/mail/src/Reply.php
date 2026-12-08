<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use SensitiveParameter;

/** One reply of a server: its code, its enhanced status code where its first line gives one, and its lines' text. */
final readonly class Reply
{
    /** @internal */
    public function __construct(
        /** The three-digit code, from 200 to 599. */
        public int $code,
        /**
         * The enhanced status code the first line starts with, such as `5.7.8` (RFC 3463), where it
         * starts with one.
         */
        #[SensitiveParameter]
        public ?string $enhanced,
        /**
         * @var list<string> the text of each line, after its code and its separator, each byte that
         *                   is no UTF-8 replaced
         */
        #[SensitiveParameter]
        public array $lines,
    ) {}

    /** Whether it is a transient failure (`4xx`), which may pass later. */
    public function transient(): bool
    {
        return intdiv($this->code, 100) === 4;
    }

    /** The reply as an error names it: its codes alone, never its text, which may repeat what the client said. */
    public function named(): string
    {
        return $this->enhanced === null ? (string) $this->code : "{$this->code} {$this->enhanced}";
    }
}
