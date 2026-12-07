<?php

declare(strict_types=1);

namespace Lunarlight\Doctor;

use JsonSerializable;
use Lunarlight\Doctor\Internal\CodeQuality;
use Lunarlight\Doctor\Internal\Github;
use Lunarlight\Doctor\Internal\Json;
use Lunarlight\Doctor\Internal\Markdown;
use Lunarlight\Doctor\Internal\Sarif;
use Lunarlight\Doctor\Internal\Text;
use SensitiveParameter;

/**
 * What a doctor found: every check it ran, in the order it ran them, under the doctor's name.
 *
 * A report is made by running checks ({@see Report::run()}), by adding what was found some other
 * way ({@see Report::push()}), or by both. It renders as lines for a person, as JSON for a
 * program, and for a CI: as annotations on a GitHub Actions run, as the Markdown of a step's
 * summary, as SARIF for code scanning and as GitLab's Code Quality report. Nothing here prints,
 * reads the environment or ends the process: where the output goes is the application's choice.
 */
final class Report implements JsonSerializable
{
    /** The version of the report format, which every report carries as `version`. */
    public const int VERSION = 1;

    /** The most bytes one step's summary may hold on GitHub Actions. */
    public const int STEP_SUMMARY = 1_048_576;

    /** @var list<Checked> */
    private array $checks = [];

    /**
     * A report with nothing in it yet, under the doctor's `name`, such as `acme doctor`: what a
     * reader of several reports tells them apart by, and what an annotation is titled with.
     */
    public function __construct(public readonly string $name) {}

    /**
     * Runs each of `checks`, one after another, and reports what they found in their order.
     * One at a time, a check that changes what the next one sees behaves the same on every run.
     *
     * @param iterable<Check> $checks
     */
    public static function run(string $name, #[SensitiveParameter] iterable $checks): self
    {
        $report = new self($name);
        foreach ($checks as $check) {
            $report->push($check->id(), $check->title(), $check->run());
        }

        return $report;
    }

    /**
     * Adds what was found under the check `id`, titled `title`, after everything already in the
     * report: how a doctor reports what it found other than through a {@see Check}.
     */
    public function push(#[SensitiveParameter] string $id, string $title, Finding $finding): void
    {
        $this->checks[] = new Checked($id, $title, $finding);
    }

    /** @return list<Checked> every check and what it found, in the order they were added */
    public function checks(): array
    {
        return $this->checks;
    }

    /**
     * The worst of its checks' statuses. A report with no check in it, or with every check
     * skipped, is skipped and does not hold: nothing was found wrong because nothing was looked at.
     */
    public function status(): Status
    {
        $worse = static fn(Status $worst, Checked $checked): Status => $worst->worst($checked->finding->status);

        return array_reduce($this->checks, $worse, Status::Skip);
    }

    /** How many checks came out as `status`. */
    public function count(Status $status): int
    {
        $counted = static fn(Checked $checked): bool => $checked->finding->status === $status;

        return \count(array_filter($this->checks, $counted));
    }

    /** The exit code the report calls for, as `codes` gives one to a warning and to a failure. */
    public function exitCode(ExitCodes $codes): int
    {
        return match ($this->status()) {
            Status::Ok, Status::Skip => 0,
            Status::Warn => $codes->warn,
            Status::Fail => $codes->fail,
        };
    }

    /**
     * The report as lines for a person: each check under its status, id and title, and one last
     * line that counts them, because the end of the output is what a terminal still shows.
     *
     * A value keeps its lines, and each line it continues on begins with `  | `, so every line of
     * the output begins with text this renderer chose: a GitHub Actions runner reads a line that
     * starts with `::` as a command, whatever printed it. Every control character, and every
     * character that shows as nothing and still changes what is read, such as a right-to-left
     * override, is written as its escape, such as `\u{202e}`.
     */
    public function text(): string
    {
        return Text::of($this);
    }

    /**
     * The report as one JSON document, as `schemas/doctor-report.schema.json` describes it: one
     * line, or indented where `pretty`. Every key is always there, a value that is not known is
     * null, and evidence whose whole value is a credential has a null value.
     */
    public function json(bool $pretty = false): string
    {
        return Json::of($this, $pretty);
    }

    /**
     * The report as GitHub Actions workflow commands: an `error` for a failure, a `warning` for a
     * warning and a `notice` for a skipped check, and nothing for one that holds. The message,
     * the title and the file are escaped as the runner's own toolkit escapes them, so a line
     * break in a value stays inside its annotation. Print it only where the run is on Actions.
     */
    public function github(): string
    {
        return Github::of($this);
    }

    /**
     * The report as GitHub Flavored Markdown, for the summary of a CI step: its name, status and
     * count, then a section for each check, failures first, then warnings, skipped checks and
     * checks that hold, each kind in the report's order.
     *
     * It is never longer than `within` bytes, by default what GitHub Actions takes for one step:
     * it keeps as many sections as fit and says in its last line how many it left out, and is
     * empty where not even its head fits. Every text of the report is made inert: each character
     * Markdown or HTML reads as syntax is written as its character reference, the dot of `www.`
     * too, so no text adds markup, HTML, a link or a mention; every control and invisible
     * character is written as its escape, as {@see \Lunarlight\Shown\Shown::lines()} writes it; and the lines of a
     * value are joined by `<br>`, so every line of the summary begins with text this renderer
     * chose.
     */
    public function markdown(int $within = self::STEP_SUMMARY): string
    {
        return Markdown::of($this, $within);
    }

    /**
     * The report as one SARIF 2.1.0 log, for code scanning: one run of a tool named after the
     * doctor, a rule for each check's id, described by its title, and a result for each check
     * that did not simply hold: `fail` and `error` for a failure, `fail` and `warning` for a
     * warning, and `open` and `none` for a skipped check.
     *
     * A result's message says what an annotation says, with `\`, `[` and `]` behind a backslash
     * so that no text is a link. A finding that points at a file is located there, from
     * `%SRCROOT%`, as a URI reference; one that points at no file is located at the whole of
     * `unplacedAt` where it is given, and nowhere otherwise, which GitHub's code scanning
     * refuses. Each result carries the finding's fingerprint as
     * `partialFingerprints.primaryLocationLineHash`.
     *
     * A log kept on this machine for an editor names `rootedAt`, the absolute directory every
     * file is written from, written with `/` or `\`, as the `file://` URI of `%SRCROOT%`. A log
     * that is uploaded names none: that URI names a machine and often a person.
     */
    public function sarif(
        #[SensitiveParameter]
        ?string $unplacedAt = null,
        #[SensitiveParameter]
        ?string $rootedAt = null,
        bool $pretty = false,
    ): string {
        return Sarif::of($this, $unplacedAt, $rootedAt, $pretty);
    }

    /**
     * The report as the JSON of GitLab's Code Quality report: an issue for each check that did not
     * simply hold and points at a file, `major` for a failure, `minor` for a warning and `info` for
     * a skipped check, with what an annotation says as its description, the check's id as its
     * check name and the finding's fingerprint. An issue is at the line its finding points at, or
     * at line 1 of its file; one that points at no file is at line 1 of `unplacedAt` where it is
     * given, and is left out otherwise, since GitLab takes no issue without a file.
     */
    public function codeQuality(#[SensitiveParameter] ?string $unplacedAt = null, bool $pretty = false): string
    {
        return CodeQuality::of($this, $unplacedAt, $pretty);
    }

    /** @return array{version: int, name: string, status: string, checks: list<Checked>} */
    public function jsonSerialize(): array
    {
        return [
            'version' => self::VERSION,
            'name' => $this->name,
            'status' => $this->status()->value,
            'checks' => $this->checks,
        ];
    }
}
