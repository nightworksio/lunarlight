<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use SensitiveParameter;

/**
 * A URL or a relative reference parted as RFC 3986 parts one, and a reference resolved against a
 * base, as the Rust crate `lunarlight-http` does both.
 *
 * Parting is the regular expression of RFC 3986, Appendix B: it takes any text, checks none of its
 * characters, and decodes nothing, so a part is a slice of the text as written. Resolving follows
 * section 5.2 strictly: a reference with a scheme is taken whole, whatever the base's scheme.
 *
 * A dump shows the scheme and how long each other part is: an authority may hold a login, and a
 * query a token.
 */
final readonly class Reference
{
    private function __construct(
        /** The scheme, before the first `:`, where the text has one. */
        #[SensitiveParameter]
        public ?string $scheme,
        /** The authority, after `//` and up to the path, where the text has one. */
        #[SensitiveParameter]
        public ?string $authority,
        /** The path, empty where the text has none. */
        #[SensitiveParameter]
        public string $path,
        /** The query, after `?` and without it, where the text has one. */
        #[SensitiveParameter]
        public ?string $query,
        /** The fragment, after `#` and without it, where the text has one. */
        #[SensitiveParameter]
        public ?string $fragment,
    ) {}

    /**
     * `text` parted into its scheme, authority, path, query and fragment.
     *
     * A scheme is the text before a `:` that comes before any `/`, `?` or `#`, and is not empty.
     */
    public static function split(#[SensitiveParameter] string $text): self
    {
        $scheme = null;
        $rest = $text;
        $at = strcspn($text, ':/?#');
        if ($at > 0 && $at < \strlen($text) && $text[$at] === ':') {
            $scheme = substr($text, 0, $at);
            $rest = substr($text, $at + 1);
        }
        $authority = null;
        if (str_starts_with($rest, '//')) {
            $after = substr($rest, 2);
            $end = strcspn($after, '/?#');
            $authority = substr($after, 0, $end);
            $rest = substr($after, $end);
        }
        $fragment = null;
        $hash = strpos($rest, '#');
        if ($hash !== false) {
            $fragment = substr($rest, $hash + 1);
            $rest = substr($rest, 0, $hash);
        }
        $query = null;
        $mark = strpos($rest, '?');
        if ($mark !== false) {
            $query = substr($rest, $mark + 1);
            $rest = substr($rest, 0, $mark);
        }

        return new self($scheme, $authority, $rest, $query, $fragment);
    }

    /**
     * `reference` resolved against `base` (RFC 3986, section 5.2), or null where the base has no
     * scheme and so is no base. Nothing is decoded or put in lower case: the parts are joined as
     * they were written, the dot segments of the path taken out.
     */
    public static function resolve(
        #[SensitiveParameter]
        string $base,
        #[SensitiveParameter]
        string $reference,
    ): ?string {
        $base = self::split($base);
        if ($base->scheme === null) {
            return null;
        }
        $reference = self::split($reference);
        $scheme = $reference->scheme ?? $base->scheme;
        $authority = $reference->authority;
        $query = $reference->query;
        if ($reference->scheme !== null || $reference->authority !== null) {
            $path = self::withoutDots($reference->path);
        } elseif ($reference->path === '') {
            $authority = $base->authority;
            $path = $base->path;
            $query = $reference->query ?? $base->query;
        } else {
            $authority = $base->authority;
            $path = self::withoutDots(str_starts_with($reference->path, '/')
                ? $reference->path
                : self::merged($base, $reference->path));
        }

        return $scheme . ':'
            . ($authority === null ? '' : '//' . $authority)
            . $path
            . ($query === null ? '' : '?' . $query)
            . ($reference->fragment === null ? '' : '#' . $reference->fragment);
    }

    /** The scheme, before the first `:`, where the text has one. */
    public function scheme(): ?string
    {
        return $this->scheme;
    }

    /** The authority, after `//` and up to the path, where the text has one. */
    public function authority(): ?string
    {
        return $this->authority;
    }

    /** The path, empty where the text has none. */
    public function path(): string
    {
        return $this->path;
    }

    /** The query, after `?` and without it, where the text has one. */
    public function query(): ?string
    {
        return $this->query;
    }

    /** The fragment, after `#` and without it, where the text has one. */
    public function fragment(): ?string
    {
        return $this->fragment;
    }

    /** @return array<string, int|string|null> */
    public function __debugInfo(): array
    {
        $length = static fn(#[SensitiveParameter] ?string $part): ?int => $part === null ? null : \strlen($part);

        return [
            'scheme' => $this->scheme,
            'authority' => $length($this->authority),
            'path' => \strlen($this->path),
            'query' => $length($this->query),
            'fragment' => $length($this->fragment),
        ];
    }

    /** A relative `path` put below the base's path (RFC 3986, section 5.2.3). */
    private static function merged(self $base, #[SensitiveParameter] string $path): string
    {
        if ($base->authority !== null && $base->path === '') {
            return '/' . $path;
        }
        $slash = strrpos($base->path, '/');

        return ($slash === false ? '' : substr($base->path, 0, $slash + 1)) . $path;
    }

    /** `path` without its `.` and `..` segments (RFC 3986, section 5.2.4). */
    private static function withoutDots(#[SensitiveParameter] string $path): string
    {
        $input = $path;
        $output = '';
        while ($input !== '') {
            if (str_starts_with($input, '../')) {
                $input = substr($input, 3);
            } elseif (str_starts_with($input, './')) {
                $input = substr($input, 2);
            } elseif (str_starts_with($input, '/./')) {
                $input = substr($input, 2);
            } elseif ($input === '/.') {
                $input = '/';
            } elseif (str_starts_with($input, '/../')) {
                $input = substr($input, 3);
                $output = self::withoutLast($output);
            } elseif ($input === '/..') {
                $input = '/';
                $output = self::withoutLast($output);
            } elseif ($input === '.' || $input === '..') {
                $input = '';
            } else {
                // The segment runs to the next `/` after its first byte, which is its own `/` or none.
                $end = 1 + strcspn($input, '/', 1);
                $output .= substr($input, 0, $end);
                $input = substr($input, $end);
            }
        }

        return $output;
    }

    /** `output` without its last segment and the `/` before it. */
    private static function withoutLast(#[SensitiveParameter] string $output): string
    {
        $slash = strrpos($output, '/');

        return substr($output, 0, $slash === false ? 0 : $slash);
    }
}
