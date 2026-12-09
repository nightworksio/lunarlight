<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use DateTimeImmutable;
use Lunarlight\Cassette\Internal\Reader;
use Lunarlight\Cassette\Internal\Writer;
use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * Recorded HTTP exchanges, read from a file's text and written to it.
 *
 * The format is `schemas/cassette.schema.json`, of which this reads and writes {@see Cassette::VERSION}
 * and refuses any other: a reader that guesses may replay a file wrongly. Version 1 gains only
 * optional fields, which a reader passes over, so every reader of it reads every file of it.
 * Nothing here reads or writes a file: the text comes from the caller and goes back to it.
 */
final readonly class Cassette
{
    /** The version of the format this writes, and the only one it reads. */
    public const int VERSION = 1;

    /**
     * What stands in place of a secret, and of each credential scrubbing takes out: the marker
     * of the secret package, so a scan for it finds what any component took out.
     */
    public const string REDACTED = Secret::REDACTED;

    /**
     * @param list<Exchange> $exchanges every exchange, in the order the requests were made
     * @param ?DateTimeImmutable $recordedAt when the recording was made, in whole seconds. A
     *                                       replay of what is valid for minutes sets its clock
     *                                       to it. Null where the file was written by hand.
     */
    public function __construct(
        #[SensitiveParameter]
        public array $exchanges = [],
        public ?DateTimeImmutable $recordedAt = null,
    ) {}

    /**
     * The cassette `json` holds, where it is within `limits`. Fields it does not know are passed
     * over, as the format asks of every reader. Its length is checked before it is decoded.
     *
     * @throws ReadError where `json` is longer than `limits` let it be, or is no cassette of
     *                   {@see Cassette::VERSION}
     */
    public static function fromJson(#[SensitiveParameter] string $json, Limits $limits = new Limits()): self
    {
        [$exchanges, $recordedAt] = Reader::read($json, $limits);

        return new self($exchanges, $recordedAt);
    }

    /**
     * The cassette as its file holds it, ending in a newline. The same cassette is the same text
     * wherever it is written.
     *
     * @throws ReadError where it holds what no reader takes, such as a URL that is not absolute,
     *                   or is longer than the default {@see Limits} let a file be
     */
    public function toJson(): string
    {
        return Writer::write($this);
    }

    /**
     * This cassette, or the one that was `written` before where both hold the same exchanges:
     * the time a recording was made and the time each answer took are no reason for a diff.
     */
    public function over(self $written): self
    {
        $same = \count($this->exchanges) === \count($written->exchanges) && array_all(
            $this->exchanges,
            static fn(Exchange $exchange, int $at): bool => $exchange->sameAs($written->exchanges[$at]),
        );

        return $same ? $written : $this;
    }
}
