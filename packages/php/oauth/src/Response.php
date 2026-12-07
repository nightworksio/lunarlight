<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use Lunarlight\Bytes\Utf8;
use Lunarlight\OAuth\Internal\HttpDate;
use SensitiveParameter;

/**
 * What a token endpoint or a provider answered, as the caller's client received it.
 *
 * Nothing here sends a request, so the caller hands over what its own client read: the status, the
 * headers in the order they arrived, and the body, or null where it was longer than the request
 * reads ({@see Request::$mostBytes}). A dump shows the body by its length alone, because a service
 * that issues a credential issues it there.
 */
final readonly class Response
{
    /** The characters Rust's `str::trim` takes from either end: Unicode's white space. */
    private const string WHITE_SPACE = '[\x{9}-\x{d}\x{20}\x{85}\x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}]';

    /**
     * @param list<array{string, string}> $headers each name and value, in the order they arrived
     */
    public function __construct(
        public int $status,
        #[SensitiveParameter]
        public array $headers,
        #[SensitiveParameter]
        public ?string $body,
    ) {}

    /** The first value of the header `name`, in any case, where it was sent. */
    public function header(string $name): ?string
    {
        foreach ($this->headers as [$named, $value]) {
            if (strcasecmp($named, $name) === 0) {
                return $value;
            }
        }

        return null;
    }

    /**
     * How long its `Retry-After` asks to wait, in seconds: the seconds it names, or the time from
     * the response's `Date` to the date it names.
     *
     * The seconds are decimal digits, with a fraction where a service writes one: `120`, `1.5`. No
     * sign, exponent or word is read as a number, so every language that reads the field reads
     * the same wait. The wait is the service's own word and has no ceiling.
     */
    public function retryAfter(): ?float
    {
        $after = $this->header('retry-after');
        if ($after === null || !Utf8::is($after)) {
            return null;
        }
        $after = trim($this->trimmed($after), " \t");
        if (\strlen($after) <= 64 && preg_match('/^[0-9]+(?:\.[0-9]+)?$/D', $after) === 1) {
            $seconds = (float) $after;

            // The most a wait can be in Rust, 2^64 seconds and less, which the crate refuses past.
            return $seconds < 18_446_744_073_709_551_616.0 ? $seconds : null;
        }
        $at = HttpDate::seconds($after);
        $date = HttpDate::seconds($this->header('date') ?? '');
        if ($at === null || $date === null || $at < $date) {
            return null;
        }

        return (float) ($at - $date);
    }

    /** @return array{status: int, headers: int, body: string} */
    public function __debugInfo(): array
    {
        return [
            'status' => $this->status,
            'headers' => \count($this->headers),
            'body' => $this->body === null ? 'longer than was read' : \strlen($this->body) . ' bytes',
        ];
    }

    private function trimmed(#[SensitiveParameter] string $text): string
    {
        return (string) preg_replace('/^' . self::WHITE_SPACE . '+|' . self::WHITE_SPACE . '+$/uD', '', $text);
    }
}
