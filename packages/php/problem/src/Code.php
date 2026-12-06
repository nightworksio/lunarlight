<?php

declare(strict_types=1);

namespace Lunarlight\Problem;

use JsonSerializable;
use Stringable;

/**
 * A stable identifier for a kind of problem, with everything that is published about it.
 *
 * Stability is the whole point: a reader who searches for a code should find the same answer
 * a year later. So a code is declared once, and carries everything that is said about it
 * everywhere. A raise site names the code and nothing else, and cannot disagree with what is
 * published.
 *
 * A project declares its codes with {@see Code::declare()}, or reads the ones its error index
 * publishes with {@see Index::read()}. Lunarlight registers no codes for anyone.
 */
final readonly class Code implements JsonSerializable, Stringable
{
    /** What a blank title is made of: the white space of ASCII, as the registry reads it. */
    private const string BLANK = " \t\n\f\r";

    /**
     * What a process that ends on a problem exits with, unless its code says otherwise: the
     * code every shell reads as a failure and nothing more.
     */
    public const int FAILURE = 1;

    private function __construct(
        /** The code, as it is shown, logged and searched for. */
        public string $code,
        /** Its place in the error index, which a problem document gives as its `type`. */
        public string $type,
        /** The HTTP status a surface answering requests says a problem with this code with. */
        public int $status,
        /** What kind of problem it is, in a few words that are the same every time. */
        public string $title,
        /** What it means and what to do about it, for a reader with no context. Markdown. */
        public string $docs,
        /** When it stopped being raised, as a version or a date, or null while it is raised. */
        public ?string $retired,
        /** How much a problem with this code matters. */
        public Severity $severity,
        /**
         * What a process that ends on a problem with this code exits with, for a script that
         * reads nothing else.
         */
        public int $exit,
        /**
         * Whether its line of the index says how much it matters, and what it exits with. A
         * declared code says each only where it is not what a code is anyway, and a published
         * one says what its file says.
         */
        private bool $saysSeverity,
        private bool $saysExit,
    ) {}

    /**
     * The code `code`, published in the error index at `index`.
     *
     * It is an {@see Severity::Error} and ends a process with {@see Code::FAILURE} unless it
     * says otherwise. The exit code is the one promise a script can read without reading
     * anything else, so it is published with the code and as stable as the code is.
     *
     * @throws Unexplained where it explains nothing: a code is letters, digits, `-` and `_`,
     *                     its status is an error's, from 400 to 599, its exit code is from 1
     *                     to 125, and its title and docs are not blank
     */
    public static function declare(
        string $index,
        string $code,
        int $status,
        string $title,
        string $docs,
        ?string $retired = null,
        Severity $severity = Severity::Error,
        int $exit = self::FAILURE,
    ): self {
        if (!self::explained($code, $status, $title, $docs) || !self::exitsWith($exit)) {
            throw new Unexplained($code);
        }

        return new self(
            $code,
            $index . '#' . strtolower($code),
            $status,
            $title,
            $docs,
            $retired,
            $severity,
            $exit,
            $severity !== Severity::Error,
            $exit !== self::FAILURE,
        );
    }

    /**
     * Whether what is said about a code explains it: it can be written in a URL, its status is
     * an error's, and neither its title nor its docs are blank.
     */
    public static function explained(string $code, int $status, string $title, string $docs): bool
    {
        return preg_match('/^[A-Za-z0-9_-]+$/D', $code) === 1
            && $status >= 400 && $status <= 599
            && trim($title, self::BLANK) !== ''
            && trim($docs, self::BLANK) !== '';
    }

    /**
     * Whether a process may exit with `exit` to say it ended on a problem: from 1 to 125.
     *
     * Zero is success, and a problem is not one. A shell answers 126 and 127 for a command it
     * could not run, and 128 and above for one a signal ended, so a script that is handed one
     * of those reads something that did not happen.
     */
    public static function exitsWith(int $exit): bool
    {
        return $exit >= 1 && $exit <= 125;
    }

    /**
     * The code as an index publishes it, which is read as it is: whether it explains itself
     * is {@see Index::after()}'s to say.
     *
     * @internal
     */
    public static function published(
        string $code,
        string $type,
        int $status,
        string $title,
        string $docs,
        ?string $retired,
        ?Severity $severity,
        ?int $exit,
    ): self {
        return new self(
            $code,
            $type,
            $status,
            $title,
            $docs,
            $retired,
            $severity ?? Severity::Error,
            $exit ?? self::FAILURE,
            $severity !== null,
            $exit !== null,
        );
    }

    /** The code alone. What is published about it is in the index. */
    public function __toString(): string
    {
        return $this->code;
    }

    /**
     * The code as its line of the index file holds it: how much it matters only where that is
     * said, and what it exits with likewise, so an index of codes that say nothing of either is
     * written without them.
     *
     * @return array<string, string|int>
     */
    public function jsonSerialize(): array
    {
        $entry = [
            'code' => $this->code,
            'type' => $this->type,
            'status' => $this->status,
        ];
        if ($this->saysSeverity) {
            $entry['severity'] = $this->severity->value;
        }
        if ($this->saysExit) {
            $entry['exit'] = $this->exit;
        }
        $entry += ['title' => $this->title, 'docs' => $this->docs];
        if ($this->retired !== null) {
            $entry['retired'] = $this->retired;
        }

        return $entry;
    }
}
