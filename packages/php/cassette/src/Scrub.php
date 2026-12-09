<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use Closure;
use LogicException;
use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Cassette\Internal\Credentials;
use Lunarlight\Cassette\Internal\Document;
use Lunarlight\Cassette\Internal\Given;
use Lunarlight\Cassette\Internal\Leaks;
use Lunarlight\Cassette\Internal\Message;
use Lunarlight\Cassette\Internal\Redact;
use Lunarlight\Cassette\Internal\Replace;
use Lunarlight\Cassette\Internal\Text;
use Lunarlight\Redact\Gate;
use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Keys;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Shape;
use Lunarlight\Redact\Spelling;
use Lunarlight\Secret\Secret;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * What a recording keeps, and what it replaces, before it is written.
 *
 * It starts with all that is known to be a credential: what the redactor removes, what the
 * headers for one carry, and every secret the recorder was told of. Each method gives another
 * scrub, and leaves this one as it is.
 *
 * The secrets it knows and the texts it replaces are held as secrets: dumping it shows neither.
 */
final class Scrub
{
    /**
     * The response headers that are kept: those that say something about the answer itself.
     * Most others are of the servers it came through, and change with every answer.
     */
    public const array KEPT = [
        'allow',
        'content-encoding',
        'content-type',
        'deprecation',
        'etag',
        'last-modified',
        'link',
        'location',
        'retry-after',
        'set-cookie',
        'sunset',
        'www-authenticate',
    ];

    /** The longest body that is kept, in bytes, unless a scrub says otherwise. */
    public const int MOST_BODY_BYTES = 1 << 20;

    private ?Keys $keys = null;

    /** @var ?list<Shape> */
    private ?array $shapes = null;

    /** The secrets, as a list of their values. */
    private SensitiveParameterValue $secrets;

    /** What is replaced, as a list of what is written and what is written in its place. */
    private SensitiveParameterValue $replace;

    private ?Ids $ids = null;

    /** @var list<string> */
    private array $headers = self::KEPT;

    private int $longest = self::MOST_BODY_BYTES;

    public function __construct()
    {
        $this->secrets = new SensitiveParameterValue([]);
        $this->replace = new SensitiveParameterValue([]);
    }

    /**
     * Removes what a redactor of `keys` and `shapes` does, where the redactor's own are left
     * out. Its marker and its known values are the scrub's own.
     *
     * @param ?list<Shape> $shapes
     */
    public function redacting(?Keys $keys = null, #[SensitiveParameter] ?array $shapes = null): self
    {
        return $this->with(static function (self $scrub) use ($keys, $shapes): void {
            $scrub->keys = $keys;
            $scrub->shapes = $shapes;
        });
    }

    /**
     * Also removes `secrets`, and refuses a recording that still holds one: for what the process
     * knows and the recorder does not send.
     */
    public function knowing(#[SensitiveParameter] string ...$secrets): self
    {
        // A secret given by name is one more, and not one in place of another of that name.
        $known = [...$this->secrets(), ...array_values($secrets)];

        return $this->with(static function (self $scrub) use ($known): void {
            $scrub->secrets = new SensitiveParameterValue($known);
        });
    }

    /** Writes `to` wherever `from` is. */
    public function replacing(#[SensitiveParameter] string $from, #[SensitiveParameter] string $to): self
    {
        $replace = [...$this->replacements(), [$from, $to]];

        return $this->with(static function (self $scrub) use ($replace): void {
            $scrub->replace = new SensitiveParameterValue($replace);
        });
    }

    /** Renumbers `ids`, other than those {@see Scrub::replacing()} writes. */
    public function renumbering(Ids $ids): self
    {
        return $this->with(static function (self $scrub) use ($ids): void {
            $scrub->ids = $ids;
        });
    }

    /** Also keeps the response header `name`. */
    public function keeping(string $name): self
    {
        return $this->with(static function (self $scrub) use ($name): void {
            $scrub->headers[] = $name;
        });
    }

    /** Leaves out a body that is longer than `bytes`. */
    public function atMost(int $bytes): self
    {
        return $this->with(static function (self $scrub) use ($bytes): void {
            $scrub->longest = $bytes;
        });
    }

    /**
     * `recording`, scrubbed: for one that was recorded elsewhere, or before these rules.
     *
     * What is removed is looked for before anything is replaced as well as after, because a
     * secret with other digits in it is found by nobody.
     *
     * @throws Refused where a credential is left in it
     * @throws InvalidRule of kind `known` where ext-lunarlight looks for the secrets and they are
     *                     too many, or too long, for it to look for at once
     */
    public function scrubbed(Cassette $recording): Cassette
    {
        // A blank one, which is in every text, the gate and redact leave out.
        $secrets = [...$this->secrets(), ...self::credentialsIn($recording)];
        $gate = new Gate(...Lists::map(Secret::of(...), $secrets));
        $known = array_merge(...Lists::map(self::spellings(...), $secrets));
        $redact = new Redact(new Redactor(Cassette::REDACTED, $this->keys, $this->shapes, $known));
        $redacted = self::each($recording, fn(Exchange $one): Exchange => $this->redacted($one, $redact, $gate));
        self::passes($gate, $redacted);
        $replacements = $this->replacements();
        $ids = $this->ids === null ? null : new Given($this->ids, array_column($replacements, 1));
        $replace = new Replace($replacements, $ids);
        $replaced = self::each($redacted, static fn(Exchange $one): Exchange => self::rewritten($one, $replace));
        self::passes($gate, $replaced);

        return $replaced;
    }

    /** @return array{keys: ?Keys, shapes: ?list<Shape>, ids: ?Ids, headers: list<string>, longest: int} */
    public function __debugInfo(): array
    {
        return [
            'keys' => $this->keys,
            'shapes' => $this->shapes,
            'ids' => $this->ids,
            'headers' => $this->headers,
            'longest' => $this->longest,
        ];
    }

    /**
     * The secrets it knows would be written with it, so there is no serialised scrub.
     *
     * @return never
     */
    public function __serialize(): array
    {
        throw new LogicException('a scrub is not serialised: the secrets it knows would be written with it');
    }

    /**
     * Nor is one made from a serialised text, which could hold anything at all.
     *
     * @param array<mixed> $data
     */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a scrub is not unserialised: make it with new Scrub');
    }

    /** @param Closure(self): void $change */
    private function with(Closure $change): self
    {
        $scrub = clone $this;
        $change($scrub);

        return $scrub;
    }

    /** @return list<string> */
    private function secrets(): array
    {
        /** @var list<string> */
        return $this->secrets->getValue();
    }

    /** @return list<array{string, string}> */
    private function replacements(): array
    {
        /** @var list<array{string, string}> */
        return $this->replace->getValue();
    }

    /** `exchange` without its credentials, and without what is not kept. */
    private function redacted(Exchange $exchange, Redact $by, Gate $gate): Exchange
    {
        $request = $exchange->request;
        $headers = array_values(Lists::filter(
            $request->headers(),
            static fn(#[SensitiveParameter] array $header): bool => !self::ofTheWire($header),
        ));
        $asked = new Asked($request->method, $request->url(), $headers, $this->keep($headers, $request->body(), $gate));
        $answer = $exchange->answer;
        if ($answer instanceof Answered) {
            $kept = array_values(Lists::filter(
                $answer->headers(),
                fn(
                    #[SensitiveParameter]
                    array $header,
                ): bool => !self::ofTheWire($header)
                    && array_any($this->headers, static fn(string $name): bool => Text::sameName($name, $header[0])),
            ));
            $answer = new Answered($answer->status, $kept, $this->keep($kept, $answer->body(), $gate));
        }

        return self::rewritten(new Exchange($asked, $answer, $exchange->latencyMs), $by);
    }

    /**
     * `body`, or why it is left out: it is too long, or a secret in it cannot be taken out or
     * seen.
     *
     * @param list<array{string, string}> $headers
     */
    private function keep(#[SensitiveParameter] array $headers, Body $body, Gate $gate): Body
    {
        $bytes = $body->bytes();
        if ($bytes === null) {
            return $body;
        }
        if (\strlen($bytes) > $this->longest) {
            return Body::omitted(Omission::TooLong);
        }
        $compressed = Lists::any(
            $headers,
            static fn(#[SensitiveParameter] array $header): bool => Text::sameName($header[0], 'content-encoding'),
        );
        $hidden = $compressed || (!Utf8::is($bytes) && $gate->finds($bytes));

        return $bytes !== '' && $hidden ? Body::omitted(Omission::Secret) : $body;
    }

    /** Throws where `gate` finds a credential in `recording`. */
    private static function passes(Gate $gate, Cassette $recording): void
    {
        $places = Leaks::in($gate, $recording);
        if ($places !== []) {
            throw Refused::leak($places);
        }
    }

    /**
     * Whether a header says how long a body was, or how it was sent, and so nothing of the body
     * a cassette holds.
     *
     * @param array{string, string} $header
     */
    private static function ofTheWire(#[SensitiveParameter] array $header): bool
    {
        [$name, $value] = $header;

        return Text::sameName($name, 'content-length') || Text::sameName($name, 'transfer-encoding')
            || (Text::sameName($name, 'content-encoding') && Text::sameName($value, 'identity'));
    }

    /**
     * `secret` as it may be written in a text, in each of redact's spellings. What is written in
     * another way is for the gate to find.
     *
     * @return list<Secret>
     */
    private static function spellings(#[SensitiveParameter] string $secret): array
    {
        return Spelling::spellings(Secret::of($secret));
    }

    /**
     * The credentials the headers of `recording` carry, which may be in a body as well.
     *
     * @return list<string>
     */
    private static function credentialsIn(Cassette $recording): array
    {
        $found = [];
        foreach ($recording->exchanges as $exchange) {
            $answer = $exchange->answer;
            $headers = [...$exchange->request->headers(), ...($answer instanceof Answered ? $answer->headers() : [])];
            foreach ($headers as [$name, $value]) {
                if (Credentials::carries($name)) {
                    $found = [...$found, ...Credentials::held($name, $value)];
                }
            }
        }

        return $found;
    }

    /** @param Closure(Exchange): Exchange $change */
    private static function each(Cassette $recording, Closure $change): Cassette
    {
        return new Cassette(array_map($change, $recording->exchanges), $recording->recordedAt);
    }

    /** `exchange` as `by` rewrites it, in the order it reads in. */
    private static function rewritten(Exchange $exchange, Message $by): Exchange
    {
        $request = $exchange->request;
        $asked = new Asked(
            $request->method,
            $by->line($request->url()),
            self::headers($request->headers(), $by),
            self::body($request->body(), $by),
        );
        $answer = $exchange->answer;
        if ($answer instanceof Answered) {
            $headers = self::headers($answer->headers(), $by);
            $answer = new Answered($answer->status, $headers, self::body($answer->body(), $by));
        }

        return new Exchange($asked, $answer, $exchange->latencyMs);
    }

    /**
     * @param list<array{string, string}> $headers
     *
     * @return list<array{string, string}>
     */
    private static function headers(#[SensitiveParameter] array $headers, Message $by): array
    {
        return Lists::map(
            static fn(#[SensitiveParameter] array $header): array => [$header[0], $by->header($header[0], $header[1])],
            $headers,
        );
    }

    /** A body that is no text is left as it is. */
    private static function body(Body $written, Message $by): Body
    {
        $text = $written->bytes();
        if ($text === null || !Utf8::is($text)) {
            return $written;
        }
        $next = Document::rewritten($text, $by) ?? $by->text($text);

        return $next === $text ? $written : Body::of($next, true);
    }
}
