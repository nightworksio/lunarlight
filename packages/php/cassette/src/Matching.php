<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use Closure;
use Lunarlight\Bytes\Form;
use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Cassette\Internal\Address;
use Lunarlight\Cassette\Internal\Json;
use Lunarlight\Cassette\Internal\Marked;
use Lunarlight\Cassette\Internal\PathTemplate;
use Lunarlight\Cassette\Internal\Text;
use SensitiveParameter;
use stdClass;

/**
 * When a request is the one that was recorded.
 *
 * The rules are the test's and not the file's: which difference matters depends on what is
 * tested. Without any, a request is the same where its method, its URL and its body are, and no
 * header is compared. A marker in what was recorded stands for any text, and two bodies of JSON
 * are the same where they say the same. Each method gives other rules, and leaves these as they
 * are.
 */
final class Matching
{
    /** @var list<PathTemplate> */
    private array $paths = [];

    /** @var ?list<string> */
    private ?array $query = null;

    /** @var list<string> */
    private array $headers = [];

    /** @var ?Closure(Body, string): bool */
    private ?Closure $body = null;

    /**
     * Also takes two paths for the same where both are paths of `template`, `/notes/{id}`,
     * whatever their values: each a run of one character or more within its segment. A path
     * with a `.` or `..` segment, encoded or not, is a path of no template.
     *
     * A parameter is `{name}`, a whole segment or part of one, as `/v1/{name}:cancel`, and the
     * rest of a template is what a path holds as it is.
     *
     * @throws NotATemplate where the text is no template
     */
    public function path(#[SensitiveParameter] string $template): self
    {
        $matching = clone $this;
        $matching->paths[] = PathTemplate::of($template);

        return $matching;
    }

    /**
     * Compares the query by the values of `keys` alone, in whatever order the keys are and
     * however the values are encoded. Without keys it is not compared.
     *
     * @param list<string> $keys
     */
    public function query(#[SensitiveParameter] array $keys): self
    {
        $matching = clone $this;
        $matching->query = $keys;

        return $matching;
    }

    /** Also compares the header `name`, every value of it. */
    public function header(string $name): self
    {
        $matching = clone $this;
        $matching->headers[] = $name;

        return $matching;
    }

    /**
     * Compares two bodies by `same`, which is given the recorded one and the bytes that were sent.
     *
     * @param Closure(Body, string): bool $same
     */
    public function body(Closure $same): self
    {
        $matching = clone $this;
        $matching->body = $same;

        return $matching;
    }

    /** Whether `request` is the one `recorded` was. */
    public function matches(Asked $recorded, Sent $request): bool
    {
        return $recorded->method === $request->method
            && $this->sameUrl($recorded->url(), Address::of($request->url()))
            && array_all($this->headers, static fn(string $name): bool => self::sameHeader($name, $recorded, $request))
            && ($this->body ?? self::sameBody(...))($recorded->body(), $request->body());
    }

    private function sameUrl(#[SensitiveParameter] string $recorded, #[SensitiveParameter] string $asked): bool
    {
        [$origin, $path, $query] = self::apart($recorded);
        [$askedOrigin, $askedPath, $askedQuery] = self::apart($asked);
        $templated = array_any(
            $this->paths,
            static fn(PathTemplate $template): bool => $template->matches($path) !== null
                && $template->matches($askedPath) !== null,
        );
        $sameQuery = $this->query === null
            ? Marked::covers($query, $askedQuery)
            : Lists::all(
                $this->query,
                static fn(
                    #[SensitiveParameter]
                    string $key,
                ): bool => self::sameEach(
                    self::values($query, $key),
                    self::values($askedQuery, $key),
                ),
            );

        return Marked::covers($origin, $askedOrigin) && (Marked::covers($path, $askedPath) || $templated) && $sameQuery;
    }

    /**
     * The origin, the path and the query of `url`. No path and `/` are one: some clients write
     * the one for the other.
     *
     * @return array{string, string, string}
     */
    private static function apart(#[SensitiveParameter] string $url): array
    {
        $mark = strpos($url, '?');
        [$whole, $query] = $mark === false ? [$url, ''] : [substr($url, 0, $mark), substr($url, $mark + 1)];
        // `https:`, nothing, the host, and the path without its first `/`. A URL without a host
        // is never one that was recorded, whatever its parts are taken for.
        $parts = explode('/', $whole, 4);

        return [implode('/', \array_slice($parts, 0, 3)), '/' . ($parts[3] ?? ''), $query];
    }

    /**
     * Each value of `key` in `query`, decoded.
     *
     * @return list<string>
     */
    private static function values(#[SensitiveParameter] string $query, #[SensitiveParameter] string $key): array
    {
        $values = [];
        foreach (Form::fields($query) as [$name, $value]) {
            if ($name === $key) {
                $values[] = $value;
            }
        }

        return $values;
    }

    /**
     * @param list<string> $recorded
     * @param list<string> $asked
     */
    private static function sameEach(#[SensitiveParameter] array $recorded, #[SensitiveParameter] array $asked): bool
    {
        return \count($recorded) === \count($asked) && Lists::all(
            $recorded,
            static fn(#[SensitiveParameter] string $one, int $at): bool => Marked::covers($one, $asked[$at]),
        );
    }

    private static function sameHeader(string $name, Asked $recorded, Sent $request): bool
    {
        return self::sameEach(
            self::headerValues($recorded->headers(), $name),
            self::headerValues($request->headers(), $name),
        );
    }

    /**
     * @param list<array{string, string}> $headers
     *
     * @return list<string>
     */
    private static function headerValues(#[SensitiveParameter] array $headers, string $name): array
    {
        $values = [];
        foreach ($headers as [$held, $value]) {
            if (Text::sameName($held, $name)) {
                $values[] = $value;
            }
        }

        return $values;
    }

    /** Whether `sent` is the `recorded` body, which any is where that was left out. */
    private static function sameBody(Body $recorded, #[SensitiveParameter] string $sent): bool
    {
        $bytes = $recorded->bytes();
        if ($bytes === null) {
            return true;
        }
        if (!Utf8::is($bytes) || !Utf8::is($sent)) {
            return $bytes === $sent;
        }
        if (Marked::covers($bytes, $sent)) {
            return true;
        }
        $one = Json::decoded($bytes);
        $other = Json::decoded($sent);

        return $one !== null && $other !== null && self::says($one[0], $other[0]);
    }

    /**
     * Whether `asked` says what `recorded` does. A marker that is a whole string also stands
     * for what is no string. A whole number and one with a point are told apart, as Rust tells
     * them.
     */
    private static function says(#[SensitiveParameter] mixed $recorded, #[SensitiveParameter] mixed $asked): bool
    {
        if (\is_string($recorded)) {
            return \is_string($asked) ? Marked::covers($recorded, $asked) : Marked::alone($recorded);
        }
        if (\is_array($recorded)) {
            return \is_array($asked) && \count($recorded) === \count($asked) && Lists::all(
                $recorded,
                static fn(#[SensitiveParameter] mixed $one, int $at): bool => self::says($one, $asked[$at]),
            );
        }
        if ($recorded instanceof stdClass) {
            $names = get_object_vars($recorded);
            $given = $asked instanceof stdClass ? get_object_vars($asked) : null;

            return $given !== null && \count($names) === \count($given) && Lists::all(
                $names,
                static fn(
                    #[SensitiveParameter]
                    mixed $held,
                    #[SensitiveParameter]
                    int|string $name,
                ): bool => \array_key_exists($name, $given)
                    && self::says($held, $given[$name]),
            );
        }

        return $recorded === $asked;
    }
}
