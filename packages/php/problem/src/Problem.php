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
 * code's title, `status` its status, `detail` what happened, and `code`, `means` and `todo`
 * the rest of the explanation.
 *
 * The technical {@see Problem::$detail} is not in the document. It is for whoever runs the
 * service, in a log or on a terminal, and a document is read by whoever called it.
 */
final class Problem implements JsonSerializable, Stringable
{
    /** The underlying technical detail, with any credential in it withheld. */
    public private(set) ?string $detail = null;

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
        $problem = new self($this->code, $this->what, $this->means, $this->todo);
        $problem->detail = Withholder::standard()->withheldText($detail);

        return $problem;
    }

    /** The HTTP status a surface answering requests says it with: its code's. */
    public function status(): int
    {
        return $this->code->status;
    }

    /** The code and what happened, on one line, for a log. */
    public function __toString(): string
    {
        return "{$this->code->code}: {$this->what}";
    }

    /**
     * @return array{
     *     type: string,
     *     title: string,
     *     status: int,
     *     detail: string,
     *     code: string,
     *     means: string,
     *     todo: string,
     * }
     */
    public function jsonSerialize(): array
    {
        return [
            'type' => $this->code->type,
            'title' => $this->code->title,
            'status' => $this->code->status,
            'detail' => $this->what,
            'code' => $this->code->code,
            'means' => $this->means,
            'todo' => $this->todo,
        ];
    }
}
