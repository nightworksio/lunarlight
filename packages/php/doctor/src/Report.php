<?php

declare(strict_types=1);

namespace Lunarlight\Doctor;

use JsonSerializable;
use Lunarlight\Doctor\Internal\Github;
use Lunarlight\Doctor\Internal\Json;
use Lunarlight\Doctor\Internal\Text;
use SensitiveParameter;

/**
 * What a doctor found: every check it ran, in the order it ran them, under the doctor's name.
 *
 * A report is made by running checks ({@see Report::run()}), by adding what was found some other
 * way ({@see Report::push()}), or by both. It renders as lines for a person, as JSON for a
 * program and as annotations for a GitHub Actions run. Nothing here prints, reads the
 * environment or ends the process: where the output goes is the application's choice.
 */
final class Report implements JsonSerializable
{
    /** The version of the report format, which every report carries as `version`. */
    public const int VERSION = 1;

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
