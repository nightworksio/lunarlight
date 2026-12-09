<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Codeowners\Internal\Forgejo;
use Lunarlight\Codeowners\Internal\GitHub;
use Lunarlight\Codeowners\Internal\GitLab;
use Lunarlight\Codeowners\Internal\Lines;
use Lunarlight\Codeowners\Internal\Parts;
use Lunarlight\Codeowners\Internal\Program;
use Lunarlight\Glob\Glob;
use SensitiveParameter;

/**
 * A CODEOWNERS file as its forge reads it: the lines it reads, in the file's order, and the
 * lines it skips, each with its reason. Made only by {@see Codeowners::read()} and
 * {@see Codeowners::with()}.
 *
 * A file names paths and people, never a secret; an owner may be an email address, which is a
 * person's, and what a caller prints is the caller's to decide. A file that is not UTF-8 is read
 * with each piece that is none as U+FFFD, as Rust's lossy reading reads it, and so is a path.
 */
final readonly class Codeowners
{
    private function __construct(
        private Forge $forge,
        private Limits $limits,
        #[SensitiveParameter]
        private Parts $parts,
    ) {}

    /**
     * The CODEOWNERS file `text`, read as `forge` reads it, within the default limits.
     *
     * @throws CodeownersError as {@see Codeowners::with()}
     */
    public static function read(Forge $forge, #[SensitiveParameter] string $text): self
    {
        return self::with($forge, $text, new Limits());
    }

    /**
     * The CODEOWNERS file `text`, read as `forge` reads it, within `limits`.
     *
     * @throws CodeownersError too long or too many lines, where the file is past `limits`, and
     *                         compiled, where a Forgejo file's expressions compile to more than
     *                         they allow together; no part of such a file is read
     */
    public static function with(Forge $forge, #[SensitiveParameter] string $text, Limits $limits): self
    {
        $text = Utf8::lossy($text);
        if (\strlen($text) > $limits->mostBytes()) {
            throw new CodeownersError(Kind::TooLong, $limits->mostBytes(), \strlen($text));
        }
        $lines = \count(Lines::of($text));
        if ($lines > $limits->mostLines()) {
            throw new CodeownersError(Kind::TooManyLines, $limits->mostLines(), $lines);
        }
        $parts = match ($forge) {
            Forge::GitHub => GitHub::read($text, $limits),
            Forge::GitLab => GitLab::read($text, $limits),
            Forge::Forgejo => Forgejo::read($text, $limits),
        };

        return new self($forge, $limits, $parts);
    }

    /** The forge it is read as. */
    public function forge(): Forge
    {
        return $this->forge;
    }

    /**
     * The lines it reads, in the file's order.
     *
     * @return list<Rule>
     */
    public function rules(): array
    {
        return $this->parts->rules;
    }

    /**
     * GitLab: its sections, the one before any heading, `codeowners`, first, and then in the
     * order their names are first written. Empty on GitHub and Forgejo.
     *
     * @return list<Section>
     */
    public function sections(): array
    {
        return $this->parts->sections;
    }

    /**
     * The lines it skips, in the file's order, each with its reason.
     *
     * @return list<Skipped>
     */
    public function skipped(): array
    {
        return $this->parts->skipped;
    }

    /**
     * The rules that decide the owners of `path`, a path below the repository's root as git
     * names it: `src/lib.rs`, with no `/` before it. A path no rule decides has no owner.
     *
     * @throws CodeownersError path too long, where `path` is longer than its limits allow
     */
    public function owners(#[SensitiveParameter] string $path): Ownership
    {
        $path = Utf8::lossy($path);
        if (\strlen($path) > $this->limits->mostPathBytes()) {
            throw new CodeownersError(Kind::PathTooLong, $this->limits->mostPathBytes(), \strlen($path));
        }

        return new Ownership(match ($this->forge) {
            Forge::GitHub => $this->last($path),
            Forge::GitLab => $this->sectioned($path),
            Forge::Forgejo => $this->every($path),
        });
    }

    /**
     * GitHub: the last rule that matches.
     *
     * @return list<Rule>
     */
    private function last(#[SensitiveParameter] string $path): array
    {
        for ($at = \count($this->parts->rules) - 1; $at >= 0; --$at) {
            if ($this->matches($at, $path)) {
                return [$this->parts->rules[$at]];
            }
        }

        return [];
    }

    /**
     * GitLab: in each section the last entry that matches, unless an exemption of the section
     * matches.
     *
     * @return list<Rule>
     */
    private function sectioned(#[SensitiveParameter] string $path): array
    {
        $decided = [];
        foreach ($this->parts->sectioned as $entries) {
            $last = null;
            foreach ($entries as $at) {
                if (!$this->matches($at, $path)) {
                    continue;
                }
                $rule = $this->parts->rules[$at];
                if ($rule->negated()) {
                    $last = null;

                    break;
                }
                $last = $rule;
            }
            if ($last !== null) {
                $decided[] = $last;
            }
        }
        usort($decided, static fn(Rule $one, Rule $other): int => $one->line() <=> $other->line());

        return $decided;
    }

    /**
     * Forgejo: every rule whose expression matches, and every negated one whose expression does
     * not.
     *
     * @return list<Rule>
     */
    private function every(#[SensitiveParameter] string $path): array
    {
        $points = Lists::map(Utf8::ord(...), Pcre::pieces('//u', $path));
        $decided = [];
        foreach ($this->parts->rules as $at => $rule) {
            $matcher = $this->parts->matchers[$at];
            if ($matcher instanceof Program && $matcher->matches($points) !== $rule->negated()) {
                $decided[] = $rule;
            }
        }

        return $decided;
    }

    /** Whether the globs of the rule at `at` match `path`. */
    private function matches(int $at, #[SensitiveParameter] string $path): bool
    {
        $matcher = $this->parts->matchers[$at];

        return \is_array($matcher) && array_any($matcher, static fn(Glob $glob): bool => $glob->matches($path));
    }
}
