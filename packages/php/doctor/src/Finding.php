<?php

declare(strict_types=1);

namespace Lunarlight\Doctor;

use JsonSerializable;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;
use Stringable;

/**
 * What one check found: how it came out, what was found, what that means and what to do.
 *
 * The three sentences are separate because their readers are: `what` is the fact, `means` the
 * consequence for a reader who does not know why it matters, and `todo` the repair, phrased as
 * something to do. A finding that warns or fails cannot be made without all three: a problem
 * that does not say what to do is a dead end. One that holds or was skipped needs only `what`,
 * and may say more.
 */
final class Finding implements JsonSerializable
{
    /** What that means for whoever runs the system, or null where it says nothing more. */
    public private(set) ?string $means = null;

    /** What to do about it, or null where there is nothing to do. */
    public private(set) ?string $todo = null;

    /** Where in a file it points, or null where it is about no file. */
    public private(set) ?Location $location = null;

    /** @var list<Evidence> what the check saw, in the order it saw it */
    public private(set) array $evidence = [];

    private function __construct(
        /** How the check came out. */
        public readonly Status $status,
        /** What was found, as a fact. Where the check was skipped, why. */
        public readonly string $what,
    ) {}

    /** What was checked holds, and `what` says what that was. */
    public static function ok(string $what): self
    {
        return new self(Status::Ok, $what);
    }

    /** The check did not run, and `what` says why, so a reader does not take its silence for a pass. */
    public static function skip(string $what): self
    {
        return new self(Status::Skip, $what);
    }

    /** It holds, at a cost or a risk worth knowing. */
    public static function warn(string $what, string $means, string $todo): self
    {
        return new self(Status::Warn, $what)->withMeans($means)->withTodo($todo);
    }

    /** It does not hold, and something will not work until `todo` is done. */
    public static function fail(string $what, string $means, string $todo): self
    {
        return new self(Status::Fail, $what)->withMeans($means)->withTodo($todo);
    }

    /** The finding, saying also what it means. */
    public function withMeans(string $means): self
    {
        $finding = clone $this;
        $finding->means = $means;

        return $finding;
    }

    /** The finding, saying also what to do: what would let a skipped check run, for one. */
    public function withTodo(string $todo): self
    {
        $finding = clone $this;
        $finding->todo = $todo;

        return $finding;
    }

    /** The finding, pointing at the file, and the line where the check knows it, in which the repair is made. */
    public function at(Location $location): self
    {
        $finding = clone $this;
        $finding->location = $location;

        return $finding;
    }

    /** The finding with one more piece of evidence, after what it has. */
    public function with(Evidence $evidence): self
    {
        $finding = clone $this;
        $finding->evidence[] = $evidence;

        return $finding;
    }

    /** The finding with one more value a report may print, as {@see Evidence::shown()} records it. */
    public function shown(string $name, #[SensitiveParameter] string|Secret|SecretText $value): self
    {
        return $this->with(Evidence::shown($name, $value));
    }

    /** The finding with one more value, written as text, as {@see Evidence::displayed()} records it. */
    public function displayed(string $name, Stringable|int|float|bool $value): self
    {
        return $this->with(Evidence::displayed($name, $value));
    }

    /** The finding with the evidence that a value is there and is not printed. */
    public function withheld(string $name): self
    {
        return $this->with(Evidence::withheld($name));
    }

    /**
     * @return array{
     *     status: string,
     *     what: string,
     *     means: ?string,
     *     todo: ?string,
     *     location: ?Location,
     *     evidence: list<Evidence>,
     * }
     */
    public function jsonSerialize(): array
    {
        return [
            'status' => $this->status->value,
            'what' => $this->what,
            'means' => $this->means,
            'todo' => $this->todo,
            'location' => $this->location,
            'evidence' => $this->evidence,
        ];
    }
}
