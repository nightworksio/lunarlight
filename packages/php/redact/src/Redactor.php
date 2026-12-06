<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use DateTimeInterface;
use Lunarlight\Native\Redact\Redactor as NativeRedactor;
use Lunarlight\Native\Redact\Report as NativeReport;
use Lunarlight\Redact\Internal\Extension;
use Lunarlight\Redact\Internal\Meaning;
use Lunarlight\Redact\Internal\Rules;
use SensitiveParameter;
use SensitiveParameterValue;
use stdClass;
use Throwable;
use UnitEnum;
use ValueError;

/**
 * Removes credentials, by every rule it was made with at once.
 *
 * - **by key** ({@see Keys}): what is under `authorization` or `client_secret` goes
 *   whatever it looks like, in JSON, and in text as settings, queries, forms and logs write
 *   it;
 * - **by shape** ({@see Shape}): text that only a credential is written as, so a token nobody
 *   registered is still caught;
 * - **by value**: the exact secrets this process holds, which need no shape at all.
 *
 * It starts with everything that ships. Forgetting to ask for a rule must not be how a token
 * is logged. Only the known values start empty, since they are the caller's.
 *
 * Redacting twice is redacting once, and twice the text is twice the work, whatever is in it:
 * a log line is written by whoever sends the request.
 *
 * Nothing shows the known values: dumping or serialising a redactor answers without them, or
 * not at all.
 *
 * Where ext-lunarlight of this version is loaded, the extension redacts, by the same rules,
 * and the code here holds none. The one redactor it is not handed is one whose marker, known
 * value or known value's name is not UTF-8: the extension's rules are text, and the code here
 * looks for bytes.
 */
final readonly class Redactor
{
    /** The longest line a stream reads whole, unless it is told otherwise. */
    public const int LONGEST_LINE = 64 * 1024;

    /** How deep a value is read. What is deeper is removed. */
    private const int DEEPEST = 256;

    /**
     * The most values of one value that are read: the value itself, every item of a list that
     * is read and what is under every field of an object that is read. A value that holds
     * more is refused as {@see TooMany}.
     *
     * What a key removes is not read and does not count, and neither does what is in a list
     * or an object deeper than 256. The bound is on the reading and not on the memory: one
     * array held in many places is read in each of them. The number is the same in every
     * language this engine is written in, so a value refused in one is refused in all.
     */
    public const int MOST_VALUES = 1_000_000;

    /** The {@see Rules}, unless the extension redacts. */
    private ?SensitiveParameterValue $rules;

    private ?NativeRedactor $native;

    /**
     * @param string $marker what is written in place of what is removed. One spelling per
     *                       redactor, because a reader searches a log for it to check that
     *                       the log was scrubbed.
     * @param ?Keys $keys the keys whose values are removed, and no others, in JSON and in text
     * @param ?list<Shape> $shapes the shapes that are removed, and no others
     * @param array<string> $known exact values to remove wherever they are written, by the
     *                             name a report gives them. Hand over credentials and nothing
     *                             beside them: an account's provider is not a secret, and
     *                             looking for it takes an ordinary word out of every line. A
     *                             blank value is left out.
     *
     * @throws InvalidRule where the marker cannot stand for a credential
     */
    public function __construct(
        string $marker = '[REDACTED]',
        ?Keys $keys = null,
        ?array $shapes = null,
        #[SensitiveParameter]
        array $known = [],
    ) {
        $nativeKeys = $keys?->native();
        if (Extension::answers() && ($keys === null || $nativeKeys !== null) && self::isText($marker, $known)) {
            $this->rules = null;
            $this->native = new NativeRedactor(
                $marker,
                $nativeKeys,
                $shapes === null ? null : array_map(static fn(Shape $shape) => $shape->native(), $shapes),
                $known,
            );

            return;
        }
        $this->native = null;
        $this->rules = new SensitiveParameterValue(Extension::without(static fn(): Rules => new Rules(
            $marker,
            $keys ?? Keys::credentials()->and(Keys::privateContent()),
            $shapes === null ? Shape::standard() : array_map(static fn(Shape $shape) => $shape->own(), $shapes),
            $known,
        )));
    }

    /**
     * `text` without what the rules match, adding what fired to `report`.
     *
     * The keys are looked for as text writes them: `password=…`, `client_secret: "…"`, a
     * query, a form, and JSON, also within a string. Use {@see self::value()} for a document
     * that can be parsed. It knows where a value ends, and this has to read it.
     */
    public function text(#[SensitiveParameter] string $text, ?Report $report = null): string
    {
        if ($this->native !== null) {
            $fired = new NativeReport();
            $redacted = $this->native->text($text, $fired);
            $report?->added($fired->toArray());

            return $redacted;
        }
        $redacted = $this->rules()->redacted($text, 0, $report ?? new Report());
        if (preg_match('//u', $text) !== 1) {
            return $redacted;
        }

        // A text that was UTF-8 stays so. A caller's shape may match half a character, and
        // what is left of it is written as the character that stands for one that is not.
        return htmlspecialchars_decode(htmlspecialchars($redacted, ENT_NOQUOTES | ENT_SUBSTITUTE), ENT_NOQUOTES);
    }

    /**
     * `value` without whatever is under one of the keys, at any depth, and without what the
     * rules over text match in every other string.
     *
     * What is under a key goes whole, a list or an object included: a client logs a header's
     * value as a list of one. A number or a boolean under any other key is left as it is.
     *
     * An object is answered as what JSON writes of it, because whoever logs it would write
     * that. Dates and cases of an enum stay as they are, and an exception becomes its class,
     * its message and where it was thrown, without the arguments of its trace.
     *
     * @throws TooMany where the value holds more than {@see self::MOST_VALUES} values
     */
    public function value(#[SensitiveParameter] mixed $value, ?Report $report = null): mixed
    {
        if ($this->native !== null) {
            $fired = new NativeReport();
            $redacted = $this->native->value($value, $fired);
            $report?->added($fired->toArray());

            return $redacted;
        }

        $read = 1;

        return $this->redacted($this->rules(), $value, $report ?? new Report(), 0, $read);
    }

    /**
     * A stream that answers as {@see self::text()} does, for text that arrives in pieces.
     *
     * @param int $longestLine the longest line it reads whole, in bytes. With 0 every line
     *                         that is not empty is too long.
     *
     * @throws ValueError where the longest line is below zero, which is no length: read as
     *                    one, it would hold nothing, and that is asked for with 0
     */
    public function stream(int $longestLine = self::LONGEST_LINE): Stream
    {
        if ($longestLine < 0) {
            throw new ValueError("a stream reads lines of 0 bytes or more whole, and {$longestLine} is fewer");
        }

        return new Stream($this->rules, $longestLine, $this->native?->stream($longestLine));
    }

    /**
     * @param int $read how many values were read so far, this one included
     *
     * @throws TooMany
     */
    private function redacted(Rules $rules, #[SensitiveParameter] mixed $value, Report $report, int $depth, int &$read): mixed
    {
        if (\is_string($value)) {
            return $this->text($value, $report);
        }
        if (
            $value === null
            || \is_scalar($value)
            || $value instanceof DateTimeInterface
            || $value instanceof UnitEnum
        ) {
            return $value;
        }
        if ($depth === self::DEEPEST) {
            return $rules->mark(Rules::OVERLONG, $report);
        }
        if ($value instanceof Throwable) {
            $value = self::described($value);
        } elseif (!\is_array($value)) {
            try {
                $value = json_decode(
                    json_encode(
                        $value,
                        JSON_THROW_ON_ERROR | JSON_INVALID_UTF8_SUBSTITUTE | JSON_PRESERVE_ZERO_FRACTION,
                    ),
                    flags: JSON_THROW_ON_ERROR,
                );
            } catch (Throwable) {
                return $rules->mark(Rules::OVERLONG, $report);
            }
        }
        if ($value instanceof stdClass) {
            return (object) $this->fields($rules, (array) $value, $report, $depth + 1, $read);
        }
        if (!\is_array($value)) {
            // JSON wrote it as text, a number or nothing, which is read at any depth.
            return $this->redacted($rules, $value, $report, $depth, $read);
        }
        if (array_is_list($value)) {
            foreach ($value as $at => $item) {
                $value[$at] = $this->redacted($rules, $item, $report, $depth + 1, self::another($read));
            }

            return $value;
        }

        return $this->fields($rules, $value, $report, $depth + 1, $read);
    }

    /**
     * `read` with one more value in it, which is the next that is read.
     *
     * @throws TooMany where that is one more than is read
     */
    private static function &another(int &$read): int
    {
        if ($read === self::MOST_VALUES) {
            throw new TooMany();
        }
        ++$read;

        return $read;
    }

    /**
     * The names of fields are text like any other: a map may be keyed by the very token it is
     * about. Where two of them come out the same, what is under them is removed too, since
     * which was whose cannot be said.
     *
     * @param array<mixed> $fields
     *
     * @return array<mixed>
     *
     * @throws TooMany
     */
    private function fields(Rules $rules, #[SensitiveParameter] array $fields, Report $report, int $depth, int &$read): array
    {
        $redacted = [];
        foreach ($fields as $name => $value) {
            $name = (string) $name;
            $shown = $this->text($name, $report);
            $rule = $rules->key($name) ?? $rules->key($shown);
            $otherwise = \is_int($value) || \is_float($value)
                ? Meaning::count($name, $value)
                : Meaning::otherwise($name, self::written($value));
            if ($rule !== null && !$otherwise) {
                if ($value !== $rules->marker) {
                    $report->add($rule);
                }
                $value = $rules->marker;
            } else {
                $value = $this->redacted($rules, $value, $report, $depth, self::another($read));
            }
            $redacted[$shown] = \array_key_exists($shown, $redacted) ? $rules->marker : $value;
        }

        return $redacted;
    }

    /** `value` as text, where it is short enough to mean something else than a credential. */
    private static function written(#[SensitiveParameter] mixed $value): string
    {
        return match (true) {
            \is_string($value) => $value,
            $value === null, \is_scalar($value) => var_export($value, true),
            default => '',
        };
    }

    /** @return array<string, mixed> */
    private static function described(#[SensitiveParameter] Throwable $thrown): array
    {
        $described = [
            'class' => $thrown::class,
            'message' => $thrown->getMessage(),
            'at' => "{$thrown->getFile()}:{$thrown->getLine()}",
            'trace' => array_map(
                static fn(array $frame): string => ($frame['file'] ?? '') . ':' . ($frame['line'] ?? ''),
                $thrown->getTrace(),
            ),
        ];

        return $thrown->getPrevious() === null ? $described : [...$described, 'previous' => $thrown->getPrevious()];
    }

    /**
     * Whether the marker, every known value and every name of one is UTF-8, which is all the
     * extension takes.
     *
     * @param array<string> $known
     */
    private static function isText(string $marker, #[SensitiveParameter] array $known): bool
    {
        foreach ([$marker, ...array_keys($known), ...array_values($known)] as $written) {
            if (preg_match('//u', (string) $written) !== 1) {
                return false;
            }
        }

        return true;
    }

    private function rules(): Rules
    {
        $rules = $this->rules?->getValue();
        \assert($rules instanceof Rules);

        return $rules;
    }
}
