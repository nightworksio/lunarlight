<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\Bytes\Lists;
use Lunarlight\ActivityPub\Internal\Digest;
use Lunarlight\Bytes\Text;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Clock\Clock;
use Lunarlight\Http\Headers;
use SensitiveParameter;

/**
 * An inbox, and what it checks of a delivery before anything reads its body.
 *
 * Every server signs a delivery with the `Signature` header of the draft RFC 9421 came of, over
 * its target, its `Host`, its `Date` and, where it has a body, its digest: the `Digest` header of
 * RFC 3230, or the `Content-Digest` of RFC 9530. An inbox takes a delivery as its sender's only
 * where all of these hold:
 *
 * 1. the signature covers the request's target, its `Host` and its `Date`, and a digest where it
 *    has a body, so that it is for this method and path, on this server, now, and of this body;
 * 2. it was signed within the window either side of the inbox's clock, so that a delivery
 *    overheard cannot be sent again later;
 * 3. its `Host` is the host the inbox serves, as the inbox knows itself and not as the sender says;
 * 4. each digest it carries names its body;
 * 5. the key it names is fetched from the key's document, and is held by the actor whose document
 *    lists it;
 * 6. the signature is that key's;
 * 7. the activity names that actor as its own, and has its own id, where it has one, on that
 *    actor's origin.
 *
 * {@see Inbox::check()} holds the first four, with no fetch, so a delivery that fails them costs
 * nothing more; it answers the {@see Signed} delivery, which names the key to fetch, and once the
 * key is known, {@see Signed::verify()} holds the rest.
 */
final readonly class Inbox
{
    /** The names every delivery's signature covers, beside a digest where it has a body. */
    public const array COVERED = ['(request-target)', 'host', 'date'];

    /** The most bytes of a `Digest` or a `Content-Digest` header read. */
    public const int MOST_DIGEST = 1024;

    /**
     * The inbox of the server that serves `host`, its name and any port, as a delivery's `Host`
     * names it. It demands that a signature covers {@see Inbox::COVERED}, and a digest where a
     * delivery has a body; that it was signed within five minutes of now either way; and reads a
     * `Signature` header within 8192 bytes, covering 16 names.
     *
     * @param list<string> $covered
     */
    public function __construct(
        #[SensitiveParameter]
        private string $host,
        #[SensitiveParameter]
        private array $covered = self::COVERED,
        private int $window = 300_000,
        private int $most = Presented::MOST,
        private int $mostCovered = Presented::MOST_COVERED,
    ) {}

    /**
     * The inbox, demanding that a signature covers `covered`, names in any case, in place of
     * {@see Inbox::COVERED}, and a digest still where a delivery has a body.
     *
     * @param list<string> $covered
     */
    public function covering(#[SensitiveParameter] array $covered): self
    {
        return new self(
            $this->host,
            Lists::map(strtolower(...), $covered),
            $this->window,
            $this->most,
            $this->mostCovered,
        );
    }

    /** The inbox, taking a delivery signed within `milliseconds` of now either way. */
    public function within(int $milliseconds): self
    {
        return new self($this->host, $this->covered, abs($milliseconds), $this->most, $this->mostCovered);
    }

    /** The inbox, reading a `Signature` header within `most` bytes, covering `covered` names. */
    public function bounded(int $most, int $covered): self
    {
        return new self($this->host, $this->covered, $this->window, $most, $covered);
    }

    /** The host it serves. */
    public function host(): string
    {
        return $this->host;
    }

    /** The delivery, signed as the inbox demands at the time `clock` tells, before any key is fetched. */
    public function check(Delivery $delivery, Clock $clock): Signed
    {
        $presented = Presented::find($delivery->headers, $this->most, $this->mostCovered);
        // An HMAC is keyed by a secret both sides hold, and an actor publishes none.
        if ($presented->algorithm === 'hmac-sha256') {
            throw new ActivityPubError('algorithm');
        }
        $bodied = $delivery->body !== '';
        $covered = $this->covered;
        if ($bodied) {
            // A body is covered through either digest: the one the signature covers is demanded,
            // and `Digest`, which every server sends, where it covers neither.
            $covered[] = $presented->covers('content-digest') ? 'content-digest' : 'digest';
        }
        $target = "https://{$this->host}{$delivery->path}";
        $now = $clock->now();
        $presented->meets(
            $covered,
            $this->window,
            $delivery->headers,
            $now->getTimestamp() * 1000 + intdiv((int) $now->format('u'), 1000),
        );
        $host = Headers::first($delivery->headers, 'host') ?? throw Presented::refusal('missing');
        $trimmed = Utf8::is($host) ? Text::trimmed($host) : $host;
        if (strcasecmp($trimmed, $this->host) !== 0) {
            throw new ActivityPubError('misdirected');
        }
        if ($bodied) {
            self::digested($delivery->headers, $delivery->body);
        }
        // Every value it covers is there and on one line, so no key is fetched for a delivery
        // that cannot hold.
        $presented->signingString($delivery->method, $target, $delivery->headers);

        return new Signed($presented, $delivery, $target);
    }

    /**
     * Nothing where every digest `headers` carry names `body`, the one the signature does not
     * cover too: a reader that trusts the other field would take another body for the one that
     * was signed.
     *
     * @param list<array{string, string}> $headers
     */
    private static function digested(#[SensitiveParameter] array $headers, #[SensitiveParameter] string $body): void
    {
        $carried = false;
        foreach (['digest' => Digest::check(...), 'content-digest' => Digest::checkContent(...)] as $name => $check) {
            $lines = Presented::all($headers, $name);
            if ($lines !== []) {
                $carried = true;
                $wrong = $check(implode(', ', $lines), $body, self::MOST_DIGEST);
                if ($wrong !== null) {
                    throw new ActivityPubError($wrong);
                }
            }
        }
        if (!$carried) {
            throw Presented::refusal('missing');
        }
    }
}
