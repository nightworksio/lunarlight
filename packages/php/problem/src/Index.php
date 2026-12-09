<?php

declare(strict_types=1);

namespace Lunarlight\Problem;

use JsonException;
use Lunarlight\Bytes\Text;
use SensitiveParameter;
use stdClass;
use Stringable;

/**
 * The error index: every code there is or has been, as a file and as a page, and the check
 * that no published code is removed or reused.
 *
 * The file is JSON, committed beside the code, and the same whichever language declared the
 * codes. A PHP application reads the index its project publishes and raises the codes in it:
 *
 * ```php
 * $errors = Index::read(file_get_contents(__DIR__ . '/errors.json'));
 * $problem = new Problem($errors->code('ACME_E0001'), …);
 * ```
 *
 * The page is Markdown, with a heading for each code, and is where each problem's `type`
 * points. `schemas/problem-index.schema.json` describes the file.
 */
final readonly class Index implements Stringable
{
    /** The version of the file's format, which a reader that finds another does not guess at. */
    public const int VERSION = 1;

    /** What the page opens with, before the first code. */
    private const string PREAMBLE = <<<'MD'
        # Errors

        Every error code there is or has been. A code is never given to another
        problem, so it is the thing to search for.
        MD . "\n";

    /** The largest number a code may end in, past which it sorts as if it ended in none. */
    private const string LARGEST = '18446744073709551615';

    /** @param list<Code> $codes */
    private function __construct(#[SensitiveParameter] private array $codes) {}

    /** The index of the codes a project declares, by family and then by number. */
    public static function of(Code ...$codes): self
    {
        usort($codes, static function (Code $one, Code $other): int {
            [$family, $number] = self::place($one);
            [$otherFamily, $otherNumber] = self::place($other);

            $order = strcmp($family, $otherFamily);

            return $order !== 0 ? $order : strcmp($number, $otherNumber);
        });

        return new self($codes);
    }

    /**
     * The index `file` holds, as {@see Index::__toString()} writes one, its codes in the order
     * it holds them.
     *
     * @throws NotAnIndex where it holds none, or one of another version
     */
    public static function read(string $file): self
    {
        try {
            $read = json_decode($file, flags: JSON_THROW_ON_ERROR);
        } catch (JsonException $unread) {
            throw new NotAnIndex('it is not JSON', $unread);
        }
        $index = self::fields($read, ['version', 'codes'], [], 'the index');
        if ($index['version'] !== self::VERSION) {
            throw new NotAnIndex('only an index of version ' . self::VERSION . ' is read here');
        }
        if (!\is_array($index['codes'])) {
            throw new NotAnIndex('its codes are not a list');
        }

        $codes = [];
        foreach ($index['codes'] as $entry) {
            $codes[] = self::entry($entry);
        }

        return new self($codes);
    }

    /** @return list<Code> every code, in order */
    public function codes(): array
    {
        return $this->codes;
    }

    /** The code `code`, or null where none is raised under that name: a retired one is not. */
    public function code(string $code): ?Code
    {
        foreach ($this->codes as $entry) {
            if ($entry->code === $code && $entry->retired === null) {
                return $entry;
            }
        }

        return null;
    }

    /**
     * This index, where it may take the place of the `published` one. An index published for
     * the first time comes after the empty one, `Index::of()`.
     *
     * @throws Refused with every way it may not: a published code that is removed, a code
     *                 that was given to another problem, and one that explains nothing
     */
    public function after(self $published): self
    {
        $refusals = [];
        foreach ($this->codes as $at => $entry) {
            if (
                !Code::explained($entry->code, $entry->status, $entry->title, $entry->docs)
                || !Code::exitsWith($entry->exit)
            ) {
                $refusals[] = new Refusal(Reason::Unexplained, $entry->code);
            }
            // A code's place on the page is spelled in lower case, so two that differ in case
            // alone would share one.
            foreach (\array_slice($this->codes, 0, $at) as $other) {
                if (strcasecmp($other->code, $entry->code) === 0) {
                    $refusals[] = new Refusal(Reason::Twice, $entry->code);
                    break;
                }
            }
        }
        foreach ($published->codes as $was) {
            $now = array_find($this->codes, static fn(Code $now): bool => $now->code === $was->code);
            $refused = Refusal::of($was, $now);
            if ($refused !== null) {
                $refusals[] = $refused;
            }
        }
        if ($refusals !== []) {
            throw new Refused($refusals);
        }

        return $this;
    }

    /**
     * The page, as Markdown: each code under a heading of its own, which is what a problem's
     * `type` points at. The heading is the code alone, because its anchor is made from all of
     * it and the code's `type` ends in that anchor.
     */
    public function page(): string
    {
        $page = self::PREAMBLE;
        foreach ($this->codes as $code) {
            $docs = Text::trimmed($code->docs);
            $retired = $code->retired === null ? '' : "\nRetired in {$code->retired}: nothing raises it any more.\n";
            // Only what its line of the file says, so a page of codes that say nothing of how
            // much they matter or what they exit with has nothing of either on it.
            $said = $code->jsonSerialize();
            $severity = isset($said['severity']) ? ", {$said['severity']}" : '';
            $exit = isset($said['exit']) ? ", exit {$said['exit']}" : '';
            $page .= "\n## `{$code->code}`\n\n**{$code->title}** (HTTP {$code->status}{$severity}{$exit})"
                . "\n\n{$docs}\n{$retired}";
        }

        return $page;
    }

    /**
     * The file, as JSON with a code to a line, so a change to one code is a change to one line
     * of the diff that shows it.
     */
    public function __toString(): string
    {
        $lines = array_map(
            static fn(Code $code): string => "\n    " . json_encode(
                $code,
                JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_LINE_TERMINATORS,
            ),
            $this->codes,
        );

        return "{\n  \"version\": " . self::VERSION . ",\n  \"codes\": [" . implode(',', $lines) . "\n  ]\n}\n";
    }

    /**
     * What sorts a code: its family, then its number, so a family that reaches ten is extended
     * rather than reshuffled. The number is written out to a width that sorts as text.
     *
     * @return array{string, string}
     */
    private static function place(Code $code): array
    {
        $family = rtrim($code->code, '0123456789');
        $number = ltrim(substr($code->code, \strlen($family)), '0');
        $width = \strlen(self::LARGEST);
        $fits = \strlen($number) < $width || (\strlen($number) === $width && strcmp($number, self::LARGEST) <= 0);

        return [$family, str_pad($fits ? $number : '', $width, '0', STR_PAD_LEFT)];
    }

    private static function entry(#[SensitiveParameter] mixed $read): Code
    {
        $entry = self::fields(
            $read,
            ['code', 'type', 'status', 'title', 'docs'],
            ['severity', 'exit', 'retired'],
            'a code',
        );
        $retired = $entry['retired'] ?? null;
        $severity = $entry['severity'] ?? null;
        $exit = $entry['exit'] ?? null;
        foreach (['code', 'type', 'title', 'docs'] as $name) {
            if (!\is_string($entry[$name])) {
                throw new NotAnIndex("the {$name} of a code is not a text");
            }
        }
        if (!\is_int($entry['status']) || $entry['status'] < 0 || $entry['status'] > 0xFFFF) {
            throw new NotAnIndex('the status of a code is not a status');
        }
        if ($retired !== null && !\is_string($retired)) {
            throw new NotAnIndex('when a code was retired is not a text');
        }
        if ($severity !== null) {
            $severity = (\is_string($severity) ? Severity::tryFrom($severity) : null)
                ?? throw new NotAnIndex('how much a code matters is not a severity');
        }
        // Any number a process can exit with is read. Whether it is one a problem may exit
        // with is for `after` to say, as it is of a status.
        if ($exit !== null && (!\is_int($exit) || $exit < 0 || $exit > 0xFF)) {
            throw new NotAnIndex('what a code exits with is not an exit code');
        }

        return Code::published(
            $entry['code'],
            $entry['type'],
            $entry['status'],
            $entry['title'],
            $entry['docs'],
            $retired,
            $severity,
            $exit,
        );
    }

    /**
     * The fields of an object that has every one of `required`, and nothing but them and
     * `optional`: a key that is misspelled is refused rather than ignored.
     *
     * @param list<string> $required
     * @param list<string> $optional
     *
     * @return array<mixed> the fields by name, where a name of digits is a number as PHP keys it
     */
    private static function fields(
        #[SensitiveParameter]
        mixed $read,
        #[SensitiveParameter]
        array $required,
        #[SensitiveParameter]
        array $optional,
        string $what,
    ): array {
        if (!$read instanceof stdClass) {
            throw new NotAnIndex("{$what} is not an object");
        }
        $fields = get_object_vars($read);
        foreach ($required as $name) {
            if (!\array_key_exists($name, $fields)) {
                throw new NotAnIndex("{$what} has no {$name}");
            }
        }
        foreach (array_keys($fields) as $name) {
            if (!\in_array($name, [...$required, ...$optional], true)) {
                throw new NotAnIndex("{$what} has a {$name}, which an index does not");
            }
        }

        return $fields;
    }
}
