<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * One link a response points onward with (RFC 8288): where it leads, and what it is to the
 * response, read as the Rust crate `lunarlight-http` reads it.
 *
 * The target is held as written, unresolved: a relative one is read against the URL that was
 * asked for, or against the link's `anchor`, and only the caller has those. It is held as a
 * secret, because a service that links to the next page of a listing often signs that link, so a
 * dump shows it redacted.
 */
final readonly class Link
{
    /**
     * The most bytes of `Link` read, all its fields together. A page of results links to a handful
     * of others; a field this long is not describing them.
     */
    public const int MOST_BYTES = 16 << 10;

    /** The most links read from one response. */
    public const int MOST_LINKS = 64;

    /** The most parameters read on one link. */
    public const int MOST_PARAMETERS = 16;

    /**
     * The parameters whose values are shown.
     *
     * Each describes the link in a grammar of its own that leaves no room for a credential. Any
     * other may carry one: `anchor` is a URI, and a service may sign it as readily as the target.
     */
    private const array SHOWN = ['hreflang', 'media', 'rel', 'rev', 'title', 'title*', 'type'];

    /** A token (RFC 9110, section 5.6.2). */
    private const string TOKEN = "/\\G[!#$%&'*+\\-.^_`|~0-9A-Za-z]+/";

    /**
     * @param list<string> $relations
     * @param list<array{string, SecretText}> $parameters
     */
    private function __construct(
        private SecretText $target,
        #[SensitiveParameter]
        private array $relations,
        #[SensitiveParameter]
        private array $parameters,
    ) {}

    /**
     * Every link in `text`, one value of a `Link` field or all its values joined by commas, in the
     * order they were written.
     *
     * @return list<self>
     *
     * @throws LinkError where the text is longer than {@see Link::MOST_BYTES}, holds more than
     *                   {@see Link::MOST_LINKS} links or a link with more than
     *                   {@see Link::MOST_PARAMETERS} parameters, or is not written as RFC 8288 says
     */
    public static function parse(#[SensitiveParameter] string $text): array
    {
        if (\strlen($text) > self::MOST_BYTES) {
            throw new LinkError(LinkFault::TooLong);
        }
        $links = [];
        $at = 0;
        $end = \strlen($text);
        while (true) {
            $at += strspn($text, " \t", $at);
            if ($at === $end) {
                return $links;
            }
            // An empty element of a list is read past (RFC 9110, section 5.6.1).
            if ($text[$at] === ',') {
                ++$at;

                continue;
            }
            if (\count($links) === self::MOST_LINKS) {
                throw new LinkError(LinkFault::TooMany);
            }
            // A link is read up to the spaces after it, and past them.
            $links[] = self::link($text, $at);
            if ($at < $end) {
                if ($text[$at] !== ',') {
                    throw new LinkError(LinkFault::Malformed);
                }
                ++$at;
            }
        }
    }

    /** Where the link leads, as it was written. */
    public function target(): SecretText
    {
        return $this->target;
    }

    /**
     * What the link is to the response, each relation as it was written: the first `rel`
     * parameter, split where it holds more than one. A link may be several things at once, as
     * `rel="next last"` says.
     *
     * @return list<string>
     */
    public function relations(): array
    {
        return $this->relations;
    }

    /**
     * Whether the link is `relation` to the response, such as `next`, `deprecation` or `sunset`.
     * A relation is matched whatever its case (RFC 8288, section 2.1), a registered name and one
     * written as a URI alike.
     */
    public function is(#[SensitiveParameter] string $relation): bool
    {
        foreach ($this->relations as $held) {
            if (strcasecmp($held, $relation) === 0) {
                return true;
            }
        }

        return false;
    }

    /**
     * The value of the parameter `name`, such as `type` or `title`, or null where it was not
     * written; the first where it was written more than once, as RFC 8288 has `rel` read.
     *
     * A parameter written without a value has an empty one. A value is held as a secret unless its
     * parameter cannot carry one, as `type` and `title` cannot.
     */
    public function parameter(string $name): ?SecretText
    {
        foreach ($this->parameters as [$held, $value]) {
            if (strcasecmp($held, $name) === 0) {
                return $value;
            }
        }

        return null;
    }

    /**
     * Every parameter, in the order written, each name in lower case: names carry no case.
     *
     * @return list<array{string, SecretText}>
     */
    public function parameters(): array
    {
        return $this->parameters;
    }

    /** `<target>` and its parameters, from `at`, which is moved past them and the spaces after them. */
    private static function link(#[SensitiveParameter] string $text, int &$at): self
    {
        if ($text[$at] !== '<') {
            throw new LinkError(LinkFault::Malformed);
        }
        $close = strpos($text, '>', $at);
        if ($close === false) {
            throw new LinkError(LinkFault::Malformed);
        }
        $target = substr($text, $at + 1, $close - $at - 1);
        if (preg_match('/[<\p{White_Space}\p{Cc}]/u', $target) !== 0) {
            throw new LinkError(LinkFault::Malformed);
        }
        $at = $close + 1;
        $parameters = [];
        while (true) {
            $at += strspn($text, " \t", $at);
            if (($text[$at] ?? '') !== ';') {
                break;
            }
            ++$at;
            if (\count($parameters) === self::MOST_PARAMETERS) {
                throw new LinkError(LinkFault::TooMany);
            }
            $parameters[] = self::parameterAt($text, $at);
        }
        $relations = [];
        foreach ($parameters as [$name, $value]) {
            if ($name === 'rel') {
                preg_match_all('/[^ \t\n\f\r]+/', $value->expose(), $words);
                $relations = $words[0];

                break;
            }
        }

        return new self(SecretText::of(Secret::of($target)), $relations, $parameters);
    }

    /**
     * `name`, `name=token` or `name="quoted"`, after its `;`, its name in lower case.
     *
     * @return array{string, SecretText}
     */
    private static function parameterAt(#[SensitiveParameter] string $text, int &$at): array
    {
        $at += strspn($text, " \t", $at);
        if (preg_match(self::TOKEN, $text, $name, 0, $at) !== 1) {
            throw new LinkError(LinkFault::Malformed);
        }
        $name = strtolower($name[0]);
        $at += \strlen($name);
        $at += strspn($text, " \t", $at);
        $value = '';
        if (($text[$at] ?? '') === '=') {
            ++$at;
            $at += strspn($text, " \t", $at);
            if (($text[$at] ?? '') === '"') {
                ++$at;
                $value = self::quoted($text, $at);
            } elseif (preg_match(self::TOKEN, $text, $token, 0, $at) === 1) {
                $value = $token[0];
                $at += \strlen($value);
            } else {
                throw new LinkError(LinkFault::Malformed);
            }
        }

        return [
            $name,
            \in_array($name, self::SHOWN, true) ? SecretText::of($value) : SecretText::of(Secret::of($value)),
        ];
    }

    /**
     * The rest of a quoted string, after its opening quote, with each escaped character taken as
     * itself (RFC 9110, section 5.6.4). It is not read where it is not closed, or holds a control
     * character other than a tab: what is not whole is not read.
     */
    private static function quoted(#[SensitiveParameter] string $text, int &$at): string
    {
        // A newline, escaped or not, is a control character, and refused whichever way it is read.
        if (preg_match('/\G((?:[^"\\\\]|\\\\.)*)"/u', $text, $found, 0, $at) !== 1) {
            throw new LinkError(LinkFault::Malformed);
        }
        $value = preg_replace('/\\\\(.)/su', '$1', $found[1]) ?? '';
        if (preg_match('/[^\P{Cc}\t]/u', $value) === 1) {
            throw new LinkError(LinkFault::Malformed);
        }
        $at += \strlen($found[0]);

        return $value;
    }
}
