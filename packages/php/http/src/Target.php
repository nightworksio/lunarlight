<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * A request's target in origin form, held to the one normal form every reader of it agrees on, as
 * the Rust crate's `Target` holds it, so that a gate that checks a path and the service that serves
 * it read the same one.
 */
final readonly class Target
{
    /** The most bytes of a target read where the caller sets no other bound, as RFC 9112 asks. */
    public const int MOST_BYTES = 8000;

    /** What a path holds as it is: the unreserved characters, the sub-delimiters, `:@/` and `%`. */
    private const string PATH = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~!$&\'()*+,;=:@/%';

    private function __construct(
        #[SensitiveParameter]
        private string $written,
        private int $pathEnd,
    ) {}

    /**
     * `raw` read as a request's target, within `most` bytes.
     *
     * @throws TargetError naming the first rule of the normal form it breaks, in the order
     *                     {@see TargetKind} lists them, and the first byte that breaks it
     */
    public static function read(#[SensitiveParameter] string $raw, int $most = self::MOST_BYTES): self
    {
        if (\strlen($raw) > $most) {
            throw new TargetError(TargetKind::TooLong, $most);
        }
        if (!str_starts_with($raw, '/')) {
            throw new TargetError(TargetKind::NotOrigin, 0);
        }
        $hash = strpos($raw, '#');
        if ($hash !== false) {
            throw new TargetError(TargetKind::NotOrigin, $hash);
        }
        $ask = strpos($raw, '?');
        $pathEnd = $ask === false ? \strlen($raw) : $ask;
        $target = new self($raw, $pathEnd);
        $segment = self::segmentFault($target->path());
        if ($segment !== null) {
            throw new TargetError(TargetKind::Segment, $segment);
        }
        $made = strspn($raw, self::PATH);
        if ($made < $pathEnd) {
            throw new TargetError(TargetKind::Character, $made);
        }
        $made = $pathEnd + strspn($raw, self::PATH . '?', $pathEnd);
        if ($made < \strlen($raw)) {
            throw new TargetError(TargetKind::Character, $made);
        }
        $escape = self::escapeFault($raw, $pathEnd);
        if ($escape !== null) {
            throw new TargetError($escape[0], $escape[1]);
        }
        foreach ($target->rawSegments() as [$start, $segment]) {
            try {
                Percent::decodeText($segment);
            } catch (PercentError $refused) {
                throw new TargetError(TargetKind::Text, $start + $refused->at);
            }
        }
        foreach ($target->rawSegments() as [$start, $segment]) {
            foreach (self::pieces($segment) as $piece) {
                if (\in_array(substr($piece, -1), ['.', ' '], true)) {
                    throw new TargetError(TargetKind::Trimmed, $start);
                }
            }
        }
        $at = $pathEnd + 1;
        foreach (explode('&', $target->query() ?? '') as $pair) {
            if (str_contains(explode('=', $pair, 2)[0], '%')) {
                throw new TargetError(TargetKind::EncodedName, $at);
            }
            $at += \strlen($pair) + 1;
        }

        return $target;
    }

    /** The target, as its bytes arrived. */
    public function asString(): string
    {
        return $this->written;
    }

    /** The path, everything before the first `?`, as it arrived. */
    public function path(): string
    {
        return substr($this->written, 0, $this->pathEnd);
    }

    /** The query, everything after the first `?`, as it arrived; null where there is no `?`. */
    public function query(): ?string
    {
        return $this->pathEnd === \strlen($this->written) ? null : substr($this->written, $this->pathEnd + 1);
    }

    /**
     * Each segment of the path after its leading `/`, decoded once: a `%2F` stays inside its segment.
     *
     * @return list<string>
     */
    public function segments(): array
    {
        return Lists::map(static fn(
            #[SensitiveParameter]
            array $segment,
        ): string => Percent::decode($segment[1]), $this->rawSegments());
    }

    /**
     * The query's parameters in the order they came, each its name and its value where it carries
     * an `=`, as they arrived; an empty one is left out.
     *
     * @return list<array{string, ?string}>
     */
    public function pairs(): array
    {
        $pairs = [];
        foreach (explode('&', $this->query() ?? '') as $pair) {
            if ($pair !== '') {
                $parts = explode('=', $pair, 2);
                $pairs[] = [$parts[0], $parts[1] ?? null];
            }
        }

        return $pairs;
    }

    /**
     * Each segment of the path and the byte it starts at.
     *
     * @return list<array{int, string}>
     */
    private function rawSegments(): array
    {
        $segments = [];
        $at = 1;
        foreach (explode('/', substr($this->path(), 1)) as $segment) {
            $segments[] = [$at, $segment];
            $at += \strlen($segment) + 1;
        }

        return $segments;
    }

    /**
     * What a segment holds between its slashes and backslashes once decoded, as a server that
     * decodes them before it reads the path parts it.
     *
     * @return list<string>
     */
    private static function pieces(#[SensitiveParameter] string $segment): array
    {
        return explode('/', str_replace('\\', '/', Percent::decode($segment)));
    }

    /**
     * The first byte of a dot segment, an empty one or a `;` in `path`, or of a segment that an
     * encoded slash or backslash parts into such a piece.
     */
    private static function segmentFault(#[SensitiveParameter] string $path): ?int
    {
        $at = 1;
        foreach (explode('/', substr($path, 1)) as $segment) {
            $last = $at + \strlen($segment) === \strlen($path);
            $pieces = self::pieces($segment);
            $parted = \count($pieces) > 1 && array_intersect($pieces, ['', '.', '..']) !== [];
            if ($segment === '.' || $segment === '..' || ($segment === '' && !$last) || $parted) {
                return $at;
            }
            $semicolon = strpos($segment, ';');
            if ($semicolon !== false) {
                return $at + $semicolon;
            }
            $at += \strlen($segment) + 1;
        }

        return null;
    }

    /**
     * The first fault of an escape in `raw`: a `%` without two hexadecimal digits, a backslash or a
     * control character in the path, or a byte that needs no escape.
     *
     * @return ?array{TargetKind, int}
     */
    private static function escapeFault(#[SensitiveParameter] string $raw, int $pathEnd): ?array
    {
        preg_match_all('/%/', $raw, $found, PREG_OFFSET_CAPTURE);
        foreach ($found[0] as [, $at]) {
            $digits = substr($raw, $at + 1, 2);
            if (strspn($digits, '0123456789abcdefABCDEF') !== 2) {
                return [TargetKind::Escape, $at];
            }
            $named = Percent::decode("%{$digits}");
            $code = \ord($named);
            if ($at < $pathEnd && $named === '\\') {
                return [TargetKind::Segment, $at];
            }
            if ($at < $pathEnd && ($code < 0x20 || $code === 0x7F)) {
                return [TargetKind::Control, $at];
            }
            if ($at < $pathEnd && strspn($named, Percent::UNRESERVED . '%') === 1) {
                return [TargetKind::NeedlessEscape, $at];
            }
        }

        return null;
    }
}
