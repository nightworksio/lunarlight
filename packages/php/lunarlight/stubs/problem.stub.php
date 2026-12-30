<?php

// The classes ext-lunarlight registers for `problem`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Problem\`. A plain value is a `readonly` property, which the
// extension serves by a getter. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Problem {
    use Lunarlight\Backoff\Backoff;
    use SensitiveParameter;
    use Stringable;
    use TypeError;
    use ValueError;

    /** How much a problem matters, by the word every language spells it with. */
    enum Severity: string
    {
        /** For the record: nothing has to be done. */
        case Advisory = 'advisory';

        /** Something is off, and will become a problem if nothing is done. */
        case Warning = 'warning';

        /** Something failed: the default. */
        case Error = 'error';

        /** Something failed that stops more than itself. */
        case Critical = 'critical';
    }

    /** Where a problem stands with respect to being put right, by the word every language spells. */
    enum State: string
    {
        /** The reader can put it right, where they read of it: the default. */
        case Actionable = 'actionable';

        /** The reader has to act, somewhere else. */
        case Guided = 'guided';

        /** Whatever raised it can put it right itself, once it is told to. */
        case Remediable = 'remediable';

        /** Nobody knows what puts it right, and what to do says whom to ask. */
        case Unknown = 'unknown';

        /** The reader said that they know, and it is not shown again until it comes back. */
        case Suppressed = 'suppressed';
    }

    /** What a step came to, by the word every language spells it with. */
    enum Came: string
    {
        /** It was done. */
        case Done = 'done';

        /** It was left out, as it did not have to be done. */
        case Skipped = 'skipped';

        /** It was begun and not done. */
        case Failed = 'failed';

        /** One before it failed, so it was not begun. */
        case NotReached = 'not_reached';
    }

    /**
     * An error that turns into the problem its reader sees. The code is the caller's, because a
     * component's error arises in many projects and each has its own codes: a caller that gives
     * different failures different codes asks the error which one it is first.
     */
    interface Explain
    {
        /** This error, explained, as the problem `code`. */
        public function explain(Code $code): Problem;
    }

    /**
     * What every refusal of the extension is, whichever component threw it: one handler matches on
     * `kind()` for any of them. A refusal that has a reason of its own holds it as `$reason`.
     */
    interface Refusal
    {
        /** What is wrong, in `snake_case`: the name it has in every language. */
        public function kind(): string;
    }

    /**
     * A kind of problem, with everything published about it: its status, its severity, what a
     * process that ends on it exits with, its title, its docs and the index that explains it. Only
     * {@see Code::declare()} makes one, and the extension keeps each declaration once for the life of
     * the process.
     */
    final class Code implements Stringable
    {
        /** What a process that ends on a problem exits with where its code names nothing else. */
        public const int FAILURE = 1;

        /** The code. */
        public readonly string $code;

        /** The status a problem with this code is answered with. */
        public readonly int $status;

        /** How much a problem with this code matters. */
        public readonly Severity $severity;

        /** What a process that ends on a problem with this code exits with. */
        public readonly int $exit;

        /** Its title, the same every time. */
        public readonly string $title;

        /** What is published about it. */
        public readonly string $docs;

        /**
         * What a problem with this code means for its reader: the sentence
         * {@see Code::meaning()} gave it, and its docs where there is none.
         */
        public readonly string $means;

        /** The error index that explains it. */
        public readonly string $index;

        /** When it stopped being raised, as a version or a date, or null while it is raised. */
        public readonly ?string $retired;

        private function __construct()
        {
        }

        /**
         * The code `code` in the index `index`, answered with `status`, titled `title`, explained by
         * `docs`, of `severity`, {@see Severity::Error} where it is left out, and exiting with `exit`.
         *
         * @throws ValueError where what is declared explains nothing: the code is not letters,
         *                    digits, `-` and `_`, the status is not from 400 to 599, the exit code not
         *                    from 1 to 125, or the title or docs are blank
         */
        public static function declare(
            string $code,
            int $status,
            string $title,
            string $docs,
            string $index,
            ?Severity $severity = null,
            int $exit = 1,
        ): self {
        }

        /**
         * The same code, saying what a problem with it `means` for its reader, whatever happened in
         * particular.
         *
         * @throws ValueError where `means` is blank
         */
        public function meaning(string $means): self
        {
        }

        /**
         * Whether what is declared about a code explains it: it can be written in a URL, its status is
         * an error's, and neither its title nor its docs are blank.
         */
        public static function explained(string $code, int $status, string $title, string $docs): bool
        {
        }

        /**
         * The same code, saying it was retired in `when`, a version or a date: it stays in the
         * index, and nothing raises it any more.
         *
         * @throws ValueError where `when` is blank
         */
        public function retiredIn(string $when): self
        {
        }

        /** Whether a process may exit with `exit` to say it ended on a problem: from 1 to 125. */
        public static function exitsWith(int $exit): bool
        {
        }

        /** Its place in the error index, which a problem document's `type` is. */
        public function uri(): string
        {
        }

        /** The code alone. */
        public function __toString(): string
        {
        }
    }

    /** One thing a problem's reader can do about it. */
    final class Remedy
    {
        /** What to do. */
        public readonly string $action;

        /** Where it is done, where the remedy names it, any credential in it withheld. */
        public readonly ?string $place;

        /**
         * The remedy `action`, phrased as something to do, and the `place` it is done, where that
         * helps: a command, a page or a setting, for the reader to see.
         */
        public function __construct(string $action, ?string $place = null)
        {
        }
    }

    /** One step of work that a problem ended part-way, with what it came to. */
    final class Step
    {
        /** What the step is called. */
        public readonly string $name;

        /** What it came to. */
        public readonly Came $came;

        /** Why it came to that, where it says so. */
        public readonly ?string $because;

        /** Whether what it did lasts: it reached somewhere that going back does not undo. */
        public readonly bool $lasting;

        /** The step `name`, which `came` to that, `because` of a word of the application's own. */
        public function __construct(string $name, Came $came, ?string $because = null, bool $lasting = false)
        {
        }
    }

    /**
     * A problem: what happened, what it means and what to do about it, under the code it is a kind
     * of. Its technical detail, any credential in it withheld, is behind {@see Problem::detail()}
     * and never in its document.
     */
    final class Problem implements Stringable
    {
        /** The kind of problem it is. */
        public readonly Code $code;

        /** What happened. */
        public readonly string $what;

        /** What it means for the reader. */
        public readonly string $means;

        /** What to do about it. */
        public readonly string $todo;

        /** How long until asking again may succeed, in milliseconds of whole seconds, where known. */
        public readonly ?int $retryAfter;

        /** The problem that led to this one, where there is one. */
        public readonly ?Problem $cause;

        /** The status it is answered with, its code's. */
        public readonly int $status;

        /** How much it matters, its code's. */
        public readonly Severity $severity;

        /** Where it stands with respect to being put right. */
        public readonly State $state;

        /** What a process that ends on it exits with, its code's. */
        public readonly int $exit;

        /**
         * The problem `code`: `what` happened, in one plain sentence, what it `means` for the reader,
         * and `todo`, phrased as something to do.
         *
         * @throws ValueError where `code` is retired, which nothing raises
         */
        public function __construct(Code $code, string $what, string $means, string $todo)
        {
        }

        /** The same problem with the technical `detail`, any credential in it withheld. */
        public function withDetail(#[SensitiveParameter] string $detail): self
        {
        }

        /**
         * The same problem, saying that asking again may succeed once `milliseconds` have passed,
         * held in whole seconds, a part of one rounded up.
         *
         * @throws ValueError where it is below 0
         */
        public function withRetryAfter(int $milliseconds): self
        {
        }

        /** The same problem, standing where `state` says. */
        public function inState(State $state): self
        {
        }

        /** The same problem, naming where what to do is done, any credential in it withheld. */
        public function todoAt(string $place): self
        {
        }

        /** The same problem, with `remedy` to try where those before it did not help. */
        public function orTry(Remedy $remedy): self
        {
        }

        /**
         * The same problem, with what each step of the work it ended came to, in the order of the
         * work, in place of any it was given before.
         *
         * @param array<Step> $steps
         * @throws TypeError where one of them is no Step
         */
        public function withSteps(array $steps): self
        {
        }

        /**
         * The same problem, its document saying in `detail_withheld` that there is a technical
         * detail which is not in it, where there is one.
         */
        public function markingDetail(): self
        {
        }

        /**
         * Each thing to do about it, the most likely first: `todo`, and each given with
         * {@see Problem::orTry()}.
         *
         * @return list<Remedy>
         */
        public function remedies(): array
        {
        }

        /**
         * What each step of the work it ended came to, in the order of the work.
         *
         * @return list<Step>
         */
        public function steps(): array
        {
        }

        /** Whether its document says that it has a detail which is not in it. */
        public function marksDetail(): bool
        {
        }

        /** The same problem, led to by `cause`. */
        public function causedBy(Problem $cause): self
        {
        }

        /**
         * The same problem, its document holding the member `name` of `value` beside its own: an
         * extension member (RFC 9457). `value` is one JSON value, as text, written into the document
         * as it is given, without the whitespace around it, after the members given before.
         *
         * @throws ValueError where the name is none every language writes, is one the document
         *                    writes itself or one given before, the problem holds as many as it
         *                    may, or the value is too long, nests too deep or is not JSON
         */
        public function withMember(string $name, #[SensitiveParameter] string $value): self
        {
        }

        /**
         * Its extension members, the JSON text of each by its name, in the order they were given.
         *
         * @return array<string, string>
         */
        public function members(): array
        {
        }

        /** The technical detail, any credential in it withheld, where it was given one. */
        public function detail(): ?string
        {
        }

        /**
         * Its problem document (RFC 9457), as the text a surface answers a request with, its
         * extension members after its own, the technical detail left out.
         */
        public function document(): string
        {
        }

        /** The code and what happened, on one line, for a log. */
        public function __toString(): string
        {
        }
    }

    /** One problem, with how many times it happened. Only the extension makes one. */
    final class Repeated
    {
        /** The problem, as it was first reported. */
        public readonly Problem $problem;

        /** How many times it happened, at least once. */
        public readonly int $times;

        /** How the count is said, `this happened 2 times`, or null where it happened once. */
        public readonly ?string $said;

        private function __construct()
        {
        }

        /**
         * `problems` with each that is the same as one before it, the same code and the same account
         * of what happened, folded into that one, which keeps its place and counts it.
         *
         * @param array<Problem> $problems
         * @return list<Repeated>
         * @throws TypeError where one of them is no Problem
         */
        public static function folded(array $problems): array
        {
        }
    }

    /**
     * How often to try, and how long to wait in between, each wait twice the one before as
     * {@see Backoff} works it out. Nothing here waits: the caller does.
     */
    final class Retry
    {
        /** How many tries in all. */
        public readonly int $attempts;

        /** How long to wait between them. */
        public readonly Backoff $backoff;

        /**
         * `attempts` tries in all, waiting as `backoff` says between them: by default the first wait
         * 200 milliseconds, each twice the one before, with no jitter.
         *
         * @throws ValueError where `attempts` is below 0 or past what 32 bits hold
         */
        public function __construct(int $attempts = 3, ?Backoff $backoff = null)
        {
        }

        /**
         * The wait in milliseconds before trying again after `attempt` attempts, moved by `draw`
         * where the backoff is jittered, or null where no attempt is left.
         *
         * @throws ValueError where `attempt` is below 0 or past 32 bits, or `draw` not from 0 to 65535
         */
        public function again(int $attempt, ?int $draw = null): ?int
        {
        }

        /**
         * How a failure reads after `attempts` attempts, or null after one.
         *
         * @throws ValueError where `attempts` is below 0 or past what 32 bits hold
         */
        public function said(int $attempts): ?string
        {
        }

        /**
         * How a failure reads after `attempts` attempts, `still failing after 3 attempts`, or null
         * after one.
         *
         * @throws ValueError where `attempts` is below 0 or past what 32 bits hold
         */
        public static function stillFailing(int $attempts): ?string
        {
        }
    }
}
