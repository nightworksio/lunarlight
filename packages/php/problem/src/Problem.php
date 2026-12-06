<?php

declare(strict_types=1);

namespace Lunarlight\Problem;

use JsonSerializable;
use Lunarlight\Secret\Withholder;
use SensitiveParameter;
use Stringable;

/**
 * Something that went wrong, in the form its reader can act on.
 *
 * What happened, what it means and what to do are required rather than a convention, so a
 * problem that explains nothing cannot be made. An error without a remedy is a dead end, and
 * "the remedy comes later" is how an error model erodes, one message at a time.
 *
 * It serialises as a problem document (RFC 9457), to be answered with {@see Problem::status()}
 * as `application/problem+json`: `type` is the code's place in the error index, `title` the
 * code's title, `status` its status, `detail` what happened, `code`, `means` and `todo` the
 * rest of the explanation, and `severity` the code's severity. Where it is known, `retry_after`
 * is the whole seconds until asking again may succeed, and where there is one, `cause` is the
 * problem that led to this one, as a document of its own.
 *
 * The technical {@see Problem::$detail} is not in the document. It is for whoever runs the
 * service, in a log or on a terminal, and a document is read by whoever called it.
 */
final class Problem implements JsonSerializable, Stringable
{
    /** The underlying technical detail, with any credential in it withheld. */
    public private(set) ?string $detail = null;

    /** How long until asking again may succeed, in whole seconds, where it is known. */
    public private(set) ?int $retryAfter = null;

    /** The problem that led to this one, where there is one. */
    public private(set) ?self $cause = null;

    /**
     * The problem `code`: `what` happened, in one plain sentence, what it `means` for the
     * reader, and `todo`, phrased as something to do rather than something to know.
     */
    public function __construct(
        public readonly Code $code,
        public readonly string $what,
        public readonly string $means,
        public readonly string $todo,
    ) {}

    /**
     * The problem with the underlying technical detail, any credential in it withheld.
     *
     * Detail is where a service's own words are quoted, and a service that echoes its
     * configuration back in an error message is ordinary. So the withholding happens here
     * rather than at each place that quotes one.
     */
    public function withDetail(#[SensitiveParameter] string $detail): self
    {
        $problem = clone $this;
        $problem->detail = Withholder::standard()->withheldText($detail);

        return $problem;
    }

    /**
     * The problem, saying that asking again may succeed once `milliseconds` have passed, and
     * not before.
     *
     * A value the problem carries and nothing more: whoever answers with it says it as a
     * `Retry-After` header, and whoever tries again decides whether to. A wait is said in whole
     * seconds, as that header says it, so a part of a second is rounded up: asking a moment
     * late costs a moment, and asking a moment early costs another refusal. A wait that is
     * already over is no wait.
     */
    public function withRetryAfter(int $milliseconds): self
    {
        $wait = max($milliseconds, 0);
        $problem = clone $this;
        $problem->retryAfter = intdiv($wait, 1000) + ($wait % 1000 === 0 ? 0 : 1);

        return $problem;
    }

    /**
     * The problem, led to by `cause`.
     *
     * Several problems often share one root: twenty requests fail because one name does not
     * resolve. Each says what happened to it, and the cause says why, once, where every one of
     * them can point at it.
     */
    public function causedBy(self $cause): self
    {
        $problem = clone $this;
        $problem->cause = $cause;

        return $problem;
    }

    /** The HTTP status a surface answering requests says it with: its code's. */
    public function status(): int
    {
        return $this->code->status;
    }

    /** How much it matters: as much as its code is declared to. */
    public function severity(): Severity
    {
        return $this->code->severity;
    }

    /** What a process that ends on it exits with: the number its code is declared with. */
    public function exit(): int
    {
        return $this->code->exit;
    }

    /** The code and what happened, on one line, for a log. */
    public function __toString(): string
    {
        return "{$this->code->code}: {$this->what}";
    }

    /**
     * @return array<string, mixed> the document, with `retry_after` and `cause` only where
     *                              there is something to say: a member that is there with
     *                              nothing in it reads as a wait of no time, or a cause that
     *                              is empty
     */
    public function jsonSerialize(): array
    {
        $document = [
            'type' => $this->code->type,
            'title' => $this->code->title,
            'status' => $this->code->status,
            'detail' => $this->what,
            'code' => $this->code->code,
            'means' => $this->means,
            'todo' => $this->todo,
            'severity' => $this->code->severity->value,
        ];
        if ($this->retryAfter !== null) {
            $document['retry_after'] = $this->retryAfter;
        }
        if ($this->cause !== null) {
            $document['cause'] = $this->cause->jsonSerialize();
        }

        return $document;
    }
}
