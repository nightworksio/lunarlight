<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Secret\Withholder;
use RuntimeException;
use SensitiveParameter;

/**
 * The answer to a JSON call is not the JSON it should be, as the Rust crate's `CallError` says it:
 * why, the status it came with, and, for a refusal, what the service said, at most
 * {@see CallError::MOST_SAID} characters of it, withheld whole before it is cut.
 */
final class CallError extends RuntimeException
{
    /** The most characters of a refusal's body that its error quotes. */
    public const int MOST_SAID = 300;

    /**
     * The most bytes of a refusal's body that are read as UTF-8 to make its excerpt, which reads
     * ahead of its cut as {@see Withholder::excerpt()} does: a long body costs nothing.
     */
    private const int MOST_READ = 4096;

    /** The kind's name, the same in every language. */
    public readonly string $kind;

    /** What a refusal's body says, withheld and cut short; null for another kind or a body not read. */
    public readonly ?string $said;

    /** @internal */
    public function __construct(
        public readonly CallKind $reason,
        /** The status the answer came with. */
        public readonly int $status,
        #[SensitiveParameter]
        ?string $body = null,
    ) {
        $this->kind = $reason->value;
        $this->said = $body === null ? null : self::excerpt($body);
        parent::__construct(match ($reason) {
            CallKind::Status => "the service answered {$status}" . ($this->said === null ? '' : ": {$this->said}"),
            CallKind::TooLong => 'the answer is longer than the request reads',
            CallKind::NotJson => 'the answer is not JSON',
        });
    }

    /** At most {@see CallError::MOST_SAID} characters of `body`, withheld before it is cut. */
    private static function excerpt(#[SensitiveParameter] string $body): string
    {
        // The cut spares reading the rest of a long body: the excerpt reads no further than its
        // first characters in any case.
        // @infection-ignore-all equivalent: the excerpt reads no further than its start
        return Withholder::standard()->excerpt(substr($body, 0, self::MOST_READ), self::MOST_SAID);
    }
}
