<?php

// The classes ext-lunarlight registers for `doctor`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Doctor\`. A plain value is a `readonly` property, which the
// extension serves by a getter. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Doctor {
    use Lunarlight\Secret\Secret;
    use Lunarlight\Secret\SecretText;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** How a check came out, the worst first, by the word every language spells it with. */
    enum Status: string
    {
        /** Something is wrong, and has to be put right. */
        case Fail = 'fail';

        /** Something is off, and nothing stops for it. */
        case Warn = 'warn';

        /** It holds. */
        case Ok = 'ok';

        /** It was not looked at. */
        case Skip = 'skip';
    }

    /**
     * Where a finding points: a file, its line and its column, each from 1. With no line it is the
     * file as a whole, and with no column the whole line.
     */
    final class Location
    {
        /** The file. */
        public readonly string $file;

        /** Its line, where it points at one. */
        public readonly ?int $line;

        /** The column of the line, where it points at one. */
        public readonly ?int $column;

        /**
         * The place `line` and `column` of `file`. A line of 0 is the file as a whole, and a column
         * of 0 the whole line, as leaving each out is.
         *
         * @throws ValueError where a line or a column is below 0 or past what 32 bits hold
         */
        public function __construct(string $file, ?int $line = null, ?int $column = null)
        {
        }
    }

    /**
     * One thing a check saw: its name, and its value where it was handed over. The value may be a
     * credential, or hold one, so it is behind {@see Evidence::value()}, and a dump shows it with
     * each secret in it redacted.
     */
    final class Evidence
    {
        /** What it is called. */
        public readonly string $name;

        /**
         * What was seen under `name`: `value`, or nothing where it is withheld, which the report
         * says. A text is held as plain and shown as it is, so a credential is handed over as a
         * {@see Secret}.
         *
         * @throws TypeError where `value` is none of those
         * @throws ValueError where a Secret is not UTF-8
         */
        public function __construct(
            string $name,
            #[SensitiveParameter]
            string|Secret|SecretText|null $value = null,
        ) {
        }

        /** Its value, or null where it was never handed over. */
        public function value(): ?SecretText
        {
        }

        /**
         * What a dump shows of it.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * One check, and what it found. A check that warns or fails says what it means and what to do,
     * since a problem that does not say what to do is a dead end; one written as sentences says all
     * three in `$what` and leaves the other two out.
     */
    final class Check
    {
        /** What names the check, the same in every run. */
        public readonly string $id;

        /** What is checked, in a few words. */
        public readonly string $title;

        /** How it came out. */
        public readonly Status $status;

        /** What it found. */
        public readonly string $what;

        /** What that means, where it says so apart. */
        public readonly ?string $means;

        /** What to do about it, where it says so apart. */
        public readonly ?string $todo;

        /** The JSON text of the messages its sentences are said by, where it was handed them. */
        public readonly ?string $said;

        /** Where it points, where it points at a file. */
        public readonly ?Location $location;

        /**
         * The check `id`, titled `title`, which came out as `status`: `what` it found, what that
         * `means` and what `todo` about it.
         *
         * `said` is the JSON text of the messages its sentences are said by, each an `id` and its
         * `arguments` under `title`, `what`, `means` or `todo`. A report writes them in its JSON,
         * for a reader that has their catalog, and refuses what is no such object.
         */
        public function __construct(
            string $id,
            string $title,
            Status $status,
            string $what,
            ?string $means = null,
            ?string $todo = null,
            ?string $said = null,
        ) {
        }

        /** The same check, pointing at `location`, in place of where it pointed before. */
        public function at(Location $location): self
        {
        }

        /** The same check, which saw `evidence` after what it saw before. */
        public function with(Evidence $evidence): self
        {
        }

        /**
         * What it saw, in the order it saw it.
         *
         * @return list<Evidence>
         */
        public function evidence(): array
        {
        }
    }

    /**
     * The codes a process exits with for a report, each from 0 to 255: of one with a warning and no
     * failure, and of one with a failure. A report that holds, and one whose every check was
     * skipped, is 0.
     */
    final class ExitCodes
    {
        /** The code of a report with a warning and no failure. */
        public readonly int $warn;

        /** The code of a report with a failure. */
        public readonly int $fail;

        /**
         * `warn` for a warning and `fail` for a failure.
         *
         * @throws ValueError for a code no process exits with
         */
        public function __construct(int $warn, int $fail)
        {
        }

        /** 1 on a failure and 0 otherwise: a warning is read, and does not stop a pipeline. */
        public static function failures(): self
        {
        }

        /** 1 on a warning and 2 on a failure: a pipeline tells the two apart, and stops on either. */
        public static function graded(): self
        {
        }
    }

    /**
     * What a doctor found: its checks in the order they ran, made once and rendered as often as it
     * is asked. Nothing here prints: where a rendering goes is the application's choice. No
     * rendering shows a secret: it is written as its redaction.
     */
    final class Report
    {
        /** The most bytes a step's summary takes: 1 MiB, as a runner takes one. */
        public const int STEP_SUMMARY = 1048576;

        /** The worst of its checks', or {@see Status::Skip} where it has none or each was skipped. */
        public readonly Status $status;

        /**
         * What the doctor `name` found: `checks`, and the JSON text of the application's own object,
         * `extension`, kept beside them: the JSON writes it as `extension` and the SARIF as its
         * run's `properties.extension`. Nothing in it is redacted, so an application writes no
         * credential into it.
         *
         * @param array<Check> $checks
         * @throws TypeError where a check is no Check
         * @throws ValueError where `extension` is not one JSON object with each key once
         */
        public function __construct(
            string $name,
            array $checks,
            #[SensitiveParameter]
            ?string $extension = null,
        ) {
        }

        /**
         * The code a process exits with for it, by `codes`, those of {@see ExitCodes::failures()}
         * where they are left out: 0 where it holds or was skipped.
         */
        public function exitCode(?ExitCodes $codes = null): int
        {
        }

        /** Its lines for a person to read. */
        public function text(): string
        {
        }

        /** Its JSON, in the format `schemas/doctor-report.schema.json` describes. */
        public function json(): string
        {
        }

        /** Its annotations on a GitHub Actions run, one for each check that did not simply hold. */
        public function github(): string
        {
        }

        /**
         * The Markdown of a step's summary, within `within` bytes.
         *
         * @throws ValueError where `within` is below 0
         */
        public function markdown(int $within = 1048576): string
        {
        }

        /**
         * Its SARIF 2.1.0 log, with a finding that points at no file put at the file `unplaced`, and
         * every file written from the directory `root`, where each is given.
         */
        public function sarif(?string $unplaced = null, ?string $root = null): string
        {
        }

        /**
         * GitLab's Code Quality report of it, with a finding that points at no file put at the file
         * `unplaced`, where it is given.
         */
        public function codeQuality(?string $unplaced = null): string
        {
        }

        /**
         * The annotations of a check run, as JSON for a program that sends them to a forge:
         * `placed`, each check that is one, and `unplaced`, the id of each that points at no file,
         * which is put at the file `unplaced` where it is given.
         */
        public function annotations(?string $unplaced = null): string
        {
        }
    }
}
