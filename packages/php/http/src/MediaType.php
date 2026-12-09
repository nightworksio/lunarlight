<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Http\Internal\Field;
use SensitiveParameter;

/**
 * A media type, such as `application/vnd.api+json; charset=utf-8`, read as RFC 9110 writes one
 * (section 8.3.1), as the Rust crate's `MediaType` reads it: a type and a subtype, each a token,
 * and parameters, each a name and a token or a quoted string.
 *
 * What a caller asks of a media type is nearly always what it is beneath its parameters, and
 * whether it is JSON or XML whatever vendor's name it goes by: RFC 6839 names the `+json` and
 * `+xml` suffixes so that a reader can tell. The type, the subtype and a parameter's name carry no
 * case, so each is held in lower case; a parameter's value is kept as written.
 */
final readonly class MediaType
{
    /** The media type of a JSON body, asked for or answered. */
    public const string JSON = 'application/json';

    /** The media type of a refusal written as a problem document (RFC 9457). */
    public const string PROBLEM = 'application/problem+json';

    /** The media type of a form's fields, as a browser sends them. */
    public const string FORM = 'application/x-www-form-urlencoded';

    /** The media type of bytes that say nothing of what they are. */
    public const string OCTET_STREAM = 'application/octet-stream';

    /** The media type of an XML document that names no vendor. */
    public const string XML = 'application/xml';

    /** The media type of plain text. */
    public const string TEXT = 'text/plain';

    /** The media type of a web page. */
    public const string HTML = 'text/html';

    /** The most bytes of a media type that are read, its parameters among them. */
    public const int MOST_BYTES = 1024;

    /** The most bytes of a type or a subtype (RFC 6838, section 4.2). */
    public const int MOST_NAME_BYTES = 127;

    /** The most parameters read on one media type. */
    public const int MOST_PARAMETERS = 16;

    /**
     * @param list<array{string, string}> $parameters each name in lower case and its value
     */
    private function __construct(
        private string $kind,
        #[SensitiveParameter]
        private string $subtype,
        #[SensitiveParameter]
        private array $parameters,
    ) {}

    /**
     * `text` read as a media type, as a `Content-Type` writes one, with space around it read past;
     * null where it is not one: longer than {@see MediaType::MOST_BYTES}, a type or a subtype longer
     * than {@see MediaType::MOST_NAME_BYTES}, more than {@see MediaType::MOST_PARAMETERS}
     * parameters, or not wholly in the grammar. An empty parameter, as a `;` at the end writes one,
     * is read past.
     */
    public static function parse(#[SensitiveParameter] string $text): ?self
    {
        return self::read($text, MediaReading::Strict);
    }

    /**
     * `text` read as a media type as `reading` says, strictly as {@see MediaType::parse()} reads it
     * or leniently, within the same bounds; null where it is not one.
     */
    public static function read(#[SensitiveParameter] string $text, MediaReading $reading): ?self
    {
        $lenient = $reading === MediaReading::Lenient;
        if (\strlen($text) > self::MOST_BYTES) {
            return null;
        }
        $at = strspn($text, " \t");
        $kind = self::name($text, $at);
        if ($kind === null || ($text[$at] ?? '') !== '/') {
            return null;
        }
        ++$at;
        $subtype = self::name($text, $at);
        if ($subtype === null) {
            return null;
        }
        $parameters = [];
        while (true) {
            $at += strspn($text, " \t", $at);
            if ($at === \strlen($text)) {
                return new self($kind, $subtype, $parameters);
            }
            if ($text[$at] !== ';') {
                return null;
            }
            ++$at;
            $at += strspn($text, " \t", $at);
            if ($at === \strlen($text) || $text[$at] === ';') {
                continue;
            }
            if (\count($parameters) === self::MOST_PARAMETERS) {
                return null;
            }
            $name = Field::token($text, $at);
            if ($name === null) {
                return null;
            }
            if ($lenient) {
                $at += strspn($text, " \t", $at);
                if ($at === \strlen($text) || $text[$at] === ';') {
                    continue;
                }
            }
            if (($text[$at] ?? '') !== '=') {
                return null;
            }
            ++$at;
            if ($lenient) {
                $at += strspn($text, " \t", $at);
            }
            if (($text[$at] ?? '') === '"') {
                ++$at;
                $value = Field::quoted($text, $at);
            } else {
                $value = $lenient ? self::loose($text, $at) : Field::token($text, $at);
            }
            if ($value === null) {
                return null;
            }
            $parameters[] = [strtolower($name), $value];
        }
    }

    /**
     * An unquoted value read leniently from `at`, which it moves past it: up to the next `;`,
     * without the space at its end, where every byte is printable ASCII, a space or a tab and none
     * is a `"`, which would start a string it does not close.
     */
    private static function loose(#[SensitiveParameter] string $text, int &$at): ?string
    {
        $length = strcspn($text, ';', $at);
        $value = rtrim(substr($text, $at, $length), " \t");
        if (preg_match('/\A[\t !#-~]*\z/', $value) !== 1) {
            return null;
        }
        $at += $length;

        return $value;
    }

    /**
     * What the media type is beneath its parameters, its base value: the type and the subtype in
     * lower case, parted by `/`.
     */
    public function essence(): string
    {
        return "{$this->kind}/{$this->subtype}";
    }

    /** The type, such as `application` or `text`. */
    public function type(): string
    {
        return $this->kind;
    }

    /** The subtype, such as `vnd.api+json`. */
    public function subtype(): string
    {
        return $this->subtype;
    }

    /**
     * The structured syntax suffix of the subtype (RFC 6838, section 4.2.8): what follows its last
     * `+`, such as `json` or `xml`; null where it has no `+` or nothing follows it.
     */
    public function suffix(): ?string
    {
        $plus = strrpos($this->subtype, '+');
        $suffix = $plus === false ? '' : substr($this->subtype, $plus + 1);

        return $suffix === '' ? null : $suffix;
    }

    /** Whether the body is JSON: `application/json`, or any type with the `+json` suffix. */
    public function isJson(): bool
    {
        return $this->essence() === self::JSON || $this->suffix() === 'json';
    }

    /** Whether the body is XML: `application/xml` or `text/xml`, or any type with the `+xml` suffix. */
    public function isXml(): bool
    {
        return \in_array($this->essence(), [self::XML, 'text/xml'], true) || $this->suffix() === 'xml';
    }

    /**
     * The value of the parameter `name`, whatever its case, as the first that names it writes it: a
     * quoted string without its quotes and its escapes.
     */
    public function parameter(string $name): ?string
    {
        return Field::parameter($this->parameters, $name);
    }

    /**
     * Every parameter, in the order written, each name in lower case.
     *
     * @return list<array{string, string}>
     */
    public function parameters(): array
    {
        return $this->parameters;
    }

    /** The media type as a `Content-Type` writes it, each value quoted where it is no token. */
    public function written(): string
    {
        $written = $this->essence();
        foreach ($this->parameters as [$name, $value]) {
            $at = 0;
            $written .= Field::token($value, $at) !== null && $at === \strlen($value)
                ? "; {$name}={$value}"
                : "; {$name}=\"" . addcslashes($value, '"\\') . '"';
        }

        return $written;
    }

    /** A type or a subtype at `at` of `text`, in lower case: a token of at most 127 bytes. */
    private static function name(#[SensitiveParameter] string $text, int &$at): ?string
    {
        $name = Field::token($text, $at);

        return $name === null || \strlen($name) > self::MOST_NAME_BYTES ? null : strtolower($name);
    }
}
