<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use DateTimeImmutable;
use LogicException;
use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Cassette\Internal\Address;
use Lunarlight\Cassette\Internal\Text;
use Lunarlight\Clock\Clock;
use Lunarlight\Clock\SystemClock;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\Response;
use Lunarlight\Http\Unanswered;
use Lunarlight\Secret\Secret;
use SensitiveParameter;
use SensitiveParameterValue;
use Throwable;

/**
 * An {@see Http} that sends through another and records what was asked and answered.
 *
 * Nothing in a request says which of it is a secret, so the recorder is told: each secret it
 * {@see Recorder::knows()} is written as a marker where a request carries it, and
 * {@see Recorder::cassette()} hands over nothing that still holds one. What the scrub finds by
 * itself, it takes out as well.
 *
 * Dumping it shows what it sends through, and nothing of what it recorded, which is not
 * scrubbed yet, or of the secrets it knows: both are held in a `SensitiveParameterValue`, which
 * neither `var_export` nor a cast to an array reads.
 */
final class Recorder implements Http
{
    /** The longest time an answer is said to take, in milliseconds: what 32 bits hold. */
    private const int LONGEST = 0xFFFF_FFFF;

    private readonly Clock $clock;

    private Scrub $scrub;

    private bool $timing = false;

    private bool $naming = false;

    /** The secrets it knows, out of every dump's reach. */
    private SensitiveParameterValue $secrets;

    /** When the first request was made. */
    private ?DateTimeImmutable $began = null;

    /**
     * Each exchange, in the order the requests were made, and null for one that has no answer yet,
     * out of every dump's reach.
     */
    private SensitiveParameterValue $exchanges;

    /** A recorder that sends through `inner` and reads the time from `clock`, or the machine's. */
    public function __construct(private readonly Http $inner, ?Clock $clock = null)
    {
        $this->clock = $clock ?? new SystemClock();
        $this->scrub = new Scrub();
        $this->secrets = new SensitiveParameterValue([]);
        $this->exchanges = new SensitiveParameterValue([]);
    }

    /** The recorder, keeping and replacing what `scrub` says. */
    public function scrubbing(Scrub $scrub): self
    {
        $this->scrub = $scrub;

        return $this;
    }

    /** The recorder, also keeping how long each answer took. It is another time in every recording. */
    public function timing(): self
    {
        $this->timing = true;

        return $this;
    }

    /**
     * The recorder, writing the name of each secret in a URL or a header: `[REDACTED:API_TOKEN]`.
     * A replay can then tell one token from another, and so can whoever reads the file.
     */
    public function naming(): self
    {
        $this->naming = true;

        return $this;
    }

    /** The recorder, knowing `secrets` as what the code under test sends and nothing may keep. */
    public function knows(Secret ...$secrets): self
    {
        // A secret given by name is one more, and not one in place of another of that name.
        $this->secrets = new SensitiveParameterValue([...$this->secrets(), ...array_values($secrets)]);

        return $this;
    }

    /**
     * Sends through the {@see Http} it wraps, and records the request and what came of it. What
     * the one it wraps throws is thrown on: an {@see HttpError} is recorded as how far its request
     * got, and anything else as {@see Unanswered::Broken}.
     */
    public function send(Sent $request): Response
    {
        // A request is recorded where it was made, and not where it was answered.
        $index = \count($this->exchanges());
        $this->record($index, null);
        $began = $this->clock->now();
        $this->began ??= $began;
        $asked = $this->asked($request);
        try {
            $received = $this->inner->send($request);
        } catch (Throwable $error) {
            $failure = $error instanceof HttpError ? $error->unanswered : Unanswered::Broken;
            $this->record($index, $this->exchange($asked, $failure, $began));

            throw $error;
        }
        $this->record($index, $this->exchange($asked, self::answered($received), $began));

        return $received;
    }

    /**
     * What was recorded, scrubbed, as its file holds it.
     *
     * @throws Refused where it still holds a credential, or cannot be written
     */
    public function cassette(): Cassette
    {
        $recorded = new Cassette(
            array_values(array_filter($this->exchanges(), static fn(?Exchange $exchange): bool => $exchange !== null)),
            $this->began ?? $this->clock->now(),
        );
        $values = array_map(static fn(Secret $secret): string => $secret->expose(), $this->secrets());
        $scrub = $this->scrub->knowing(...$values);
        try {
            // As its file holds it, so that the one read and this one are equal, and within the
            // default limits, so that every reader takes it.
            return Cassette::fromJson($scrub->scrubbed($recorded)->toJson());
        } catch (ReadError $error) {
            throw Refused::format($error);
        }
    }

    /** @return array{inner: Http} */
    public function __debugInfo(): array
    {
        return ['inner' => $this->inner];
    }

    /**
     * What it recorded is not scrubbed yet, and the secrets it knows are kept with it, so there
     * is no serialised recorder: {@see Recorder::cassette()} is what may be written.
     *
     * @return never
     */
    public function __serialize(): array
    {
        throw new LogicException('a recorder is not serialised: write its cassette, which is scrubbed');
    }

    /**
     * Nor is one made from a serialised text, which could hold anything at all.
     *
     * @param array<mixed> $data
     */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a recorder is not unserialised: make it with new Recorder');
    }

    /** @return list<Secret> the secrets it knows, in the order it was told them */
    private function secrets(): array
    {
        /** @var list<Secret> */
        return $this->secrets->getValue();
    }

    /** @return array<int, ?Exchange> each exchange, and null for one that has no answer yet */
    private function exchanges(): array
    {
        /** @var array<int, ?Exchange> */
        return $this->exchanges->getValue();
    }

    /** Records `exchange` as the one at `index`: null where its request has no answer yet. */
    private function record(int $index, ?Exchange $exchange): void
    {
        $exchanges = $this->exchanges();
        $exchanges[$index] = $exchange;
        $this->exchanges = new SensitiveParameterValue($exchanges);
    }

    private function exchange(Asked $request, Answered|Unanswered $answer, DateTimeImmutable $began): Exchange
    {
        $ended = $this->clock->now();
        $took = intdiv(self::microseconds($ended) - self::microseconds($began), 1000);
        $latency = $took <= self::LONGEST ? max($took, 0) : 0;

        return new Exchange($request, $answer, $this->timing ? $latency : null);
    }

    private static function microseconds(DateTimeImmutable $time): int
    {
        return $time->getTimestamp() * 1_000_000 + $time->getMicrosecond();
    }

    /** `request` as the cassette keeps it, with a marker for each secret it carries. */
    private function asked(Sent $request): Asked
    {
        return new Asked(
            $request->method,
            Address::of($this->marked(Utf8::lossy($request->url()))),
            self::recorded(Lists::map(
                fn(
                    #[SensitiveParameter]
                    array $header,
                ): array => [
                    Utf8::lossy($header[0]),
                    $this->marked(Utf8::lossy($header[1])),
                ],
                $request->headers(),
            )),
            Body::of($request->body()),
        );
    }

    /** `text` with a marker for each secret in it, by name where that was asked for. */
    private function marked(#[SensitiveParameter] string $text): string
    {
        $longest = $this->secrets();
        usort(
            $longest,
            static fn(Secret $one, Secret $other): int => \strlen($other->expose()) <=> \strlen($one->expose()),
        );
        foreach ($longest as $secret) {
            if ($secret->expose() !== '') {
                $marker = $this->naming && $secret->name !== null ? (string) $secret : Cassette::REDACTED;
                $text = str_replace($secret->expose(), $marker, $text);
            }
        }

        return $text;
    }

    /** What the client handed on, with its headers as UTF-8. A body it did not keep is too long. */
    private static function answered(Response $received): Answered
    {
        $body = $received->body();

        return new Answered(
            $received->status,
            self::recorded(Lists::map(
                static fn(
                    #[SensitiveParameter]
                    array $header,
                ): array => [
                    Utf8::lossy($header[0]),
                    Utf8::lossy($header[1]),
                ],
                $received->headers(),
            )),
            $body === null ? Body::omitted(Omission::TooLong) : Body::of($body),
        );
    }

    /**
     * `headers` as a recording holds them: each value without the spaces and tabs at its ends, which
     * RFC 9110 says are no part of it and a client trims as it reads it, and without a header that is
     * still none, as one a host passed on with a control byte inside is not.
     *
     * A reader of a recording refuses such a header, so written as it is, it would make the whole
     * recording one that cannot be read back, by the recorder itself among the rest.
     *
     * @param list<array{string, string}> $headers
     *
     * @return list<array{string, string}>
     */
    private static function recorded(#[SensitiveParameter] array $headers): array
    {
        $kept = [];
        foreach ($headers as [$name, $value]) {
            $value = trim($value, " \t");
            if (Headers::malformed($name, $value) === null) {
                $kept[] = [$name, $value];
            }
        }

        return $kept;
    }
}
