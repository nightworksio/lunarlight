<?php

declare(strict_types=1);

namespace Lunarlight\Ci;

use Lunarlight\Bytes\Json;
use Lunarlight\Http\CallError;
use Lunarlight\Http\Done;
use Lunarlight\Http\Flow;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\MediaReading;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Step;
use Lunarlight\Secret\Secret;
use SensitiveParameter;
use stdClass;

/**
 * The request for the run's ID token, and how its answer is read: a flow of one request, so
 * `Flows::run()` sends it through any client. Its URL and its bearer token are secrets, which a
 * dump of the request does not show.
 *
 * @implements Flow<Secret>
 */
final readonly class Asking implements Flow
{
    /** @internal */
    public function __construct(
        /** The request to send. */
        public Request $request,
        /** The field of the answer the token is under: GitHub's `value`, Azure's `oidcToken`. */
        #[SensitiveParameter]
        private string $field,
        /** The audience asked, which the token is checked to name. */
        private ?string $audience,
        /** The CI that is asked. */
        public Ci $ci,
    ) {}

    public function start(): Request
    {
        return $this->request;
    }

    /** @return Done<Secret> */
    public function answer(#[SensitiveParameter] Response $response): Step
    {
        return new Done($this->read($response));
    }

    /**
     * Unreachable, naming the CI that was asked: what a caller throws where nothing answered the
     * request, as `error` says, in place of {@see IdTokenError::unreachable()}, which knows no CI.
     */
    public function unanswered(HttpError $error): IdTokenError
    {
        return new IdTokenError(IdTokenKind::Unreachable, $this->ci, $error);
    }

    /**
     * The token `response` answers.
     *
     * @throws IdTokenError {@see IdTokenKind::Refused} where the status is no success, quoting what
     *                      the CI said withheld; {@see IdTokenKind::TooLong} where the answer is
     *                      longer than is read; {@see IdTokenKind::Unanswered} where it is not JSON
     *                      with the token as text where the CI writes it; and as
     *                      {@see IdToken::checked()} refuses the token
     */
    public function read(#[SensitiveParameter] Response $response): Secret
    {
        try {
            $body = $response->jsonBody(MediaReading::Lenient);
        } catch (CallError $call) {
            throw IdTokenError::called($call, $this->ci);
        }
        $answer = Json::tree($body)[0] ?? null;
        $token = $answer instanceof stdClass ? $answer->{$this->field} ?? null : null;
        if (!\is_string($token) || $token === '') {
            throw new IdTokenError(IdTokenKind::Unanswered, $this->ci);
        }

        return IdToken::checked($token, $this->audience, $this->ci);
    }

    /** @return array{ci: string, request: Request, audience: ?string} */
    public function __debugInfo(): array
    {
        return ['ci' => $this->ci->value, 'request' => $this->request, 'audience' => $this->audience];
    }
}
