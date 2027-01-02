<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Psr;

use Closure;
use Lunarlight\Secret\Secret;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Sent;
use Lunarlight\Webhook\Verified;
use Lunarlight\Webhook\Verifier;
use Psr\Http\Message\ResponseFactoryInterface;
use Psr\Http\Message\ResponseInterface;
use Psr\Http\Message\ServerRequestInterface;
use Psr\Http\Message\StreamFactoryInterface;
use Psr\Http\Message\StreamInterface;
use Psr\Http\Server\MiddlewareInterface;
use Psr\Http\Server\RequestHandlerInterface;
use SensitiveParameter;
use Throwable;

/**
 * Lets a delivery through once it is verified, with its {@see Verified} as the request's attribute
 * of that name.
 *
 * A body of more than the most bytes is answered 413, and never read whole. Every other request gets
 * the same empty 401, so it says nothing to whoever is guessing: one the verifier refuses, one that
 * is a replay, and one anything else is thrown for, so a request that cannot be read is never let
 * through and never answered otherwise.
 *
 * A delivery is remembered before it is handled. Where its handler throws, or answers that the server
 * failed, a 5xx, it is forgotten, so that its sender's next attempt is handled.
 */
final readonly class VerifyWebhook implements MiddlewareInterface
{
    /** The most bytes of a body where no other number is given: 1 MiB. */
    public const int MOST_BODY_BYTES = 1_048_576;

    /** How many bytes of a body are asked for at a time. */
    private const int CHUNK = 65_536;

    /**
     * The address a vendor signs may carry a credential of its own, so it is held as a secret, which
     * no printer shows.
     */
    private ?Secret $url;

    /**
     * @param Replays $replays whether a delivery that comes again is refused, and by which store
     * @param string|Secret|null $url the address the vendor was given, without a query, for a vendor
     *                                that signs it
     * @param ?Closure(Refused): mixed $refused told why a delivery is refused, such as to log it
     * @param ?Closure(Throwable): mixed $failed told what else was thrown over a delivery, such as to
     *                                           log it, a store that did not forget one included; what
     *                                           the handler throws is thrown on, and not told here
     * @param int<0, max> $mostBodyBytes the most bytes of a body, which is held in memory
     */
    public function __construct(
        private Verifier $verifier,
        private ResponseFactoryInterface $responses,
        private StreamFactoryInterface $streams,
        private Replays $replays,
        #[SensitiveParameter]
        string|Secret|null $url = null,
        private ?Closure $refused = null,
        private ?Closure $failed = null,
        private int $mostBodyBytes = self::MOST_BODY_BYTES,
    ) {
        $this->url = \is_string($url) ? new Secret($url) : $url;
    }

    public function process(ServerRequestInterface $request, RequestHandlerInterface $handler): ResponseInterface
    {
        try {
            $body = $this->body($request->getBody());
            if ($body === null) {
                return $this->responses->createResponse(413);
            }
            $verified = $this->replays->once(
                $this->verifier->verify($request->getHeaders(), $body, $this->sent($request)),
            );
        } catch (Refused $refused) {
            $this->refused?->__invoke($refused);

            return $this->responses->createResponse(401);
        } catch (Throwable $failed) {
            $this->failed?->__invoke($failed);

            return $this->responses->createResponse(401);
        }
        try {
            // The body may be one that can be read once, and then nothing would be left of it.
            $answer = $handler->handle(
                $request->withBody($this->streams->createStream($body))->withAttribute(Verified::class, $verified),
            );
        } catch (Throwable $thrown) {
            $this->release($verified);

            throw $thrown;
        }
        if ($answer->getStatusCode() >= 500) {
            $this->release($verified);
        }

        return $answer;
    }

    /** The whole of `stream`, or nothing where it is longer than a body may be. */
    private function body(StreamInterface $stream): ?string
    {
        // A length the stream knows is believed where it is too long, and only there: the bytes are
        // counted as they are read whatever it says.
        $size = $stream->getSize();
        if ($size !== null && $size > $this->mostBodyBytes) {
            return null;
        }
        if ($stream->isSeekable()) {
            $stream->rewind();
        }
        $body = '';
        do {
            $read = $stream->read(self::CHUNK);
            $body .= $read;
            if (\strlen($body) > $this->mostBodyBytes) {
                return null;
            }
        } while ($read !== '');

        return $body;
    }

    /** Forgets a delivery that was not handled. What the handler did is answered whatever comes of it. */
    private function release(Verified $verified): void
    {
        try {
            $this->replays->release($verified);
        } catch (Throwable $failed) {
            $this->failed?->__invoke($failed);
        }
    }

    private function sent(ServerRequestInterface $request): ?Sent
    {
        if ($this->url === null) {
            return null;
        }
        $query = $request->getUri()->getQuery();

        return new Sent($request->getMethod(), $this->url->expose() . ($query === '' ? '' : "?{$query}"));
    }
}
