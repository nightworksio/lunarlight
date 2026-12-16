<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use DateTimeImmutable;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\Subject;
use Lunarlight\Crypto\Vapid;
use Lunarlight\Crypto\VapidClaims;
use Lunarlight\Crypto\VapidKey;
use Lunarlight\Crypto\Verifier;
use Lunarlight\Secret\Secret;
use RuntimeException;

/**
 * What the classes of `Lunarlight\Crypto\` answer the vectors of `vapid/key/`, `vapid/subject/` and
 * `vapid/token/`, as the crate's own runner answers them: a key is the same key once its private
 * half is read again, a token's signature is drawn, so it is checked by the key's public half and not
 * compared, and the `Authorization` value carries the token as a secret.
 */
final class VapidAnswers
{
    /** The kinds of case answered here, by how a case's name starts. */
    public const array KINDS = ['vapid/'];

    /** What the case `case` of one of {@see self::KINDS} answers. */
    public static function answer(string $case, Input $input): mixed
    {
        return match (true) {
            str_starts_with($case, 'vapid/key/') => self::key($input),
            str_starts_with($case, 'vapid/subject/') => Subject::of($input->text('subject'))->text(),
            str_starts_with($case, 'vapid/token/') => self::token($input),
            default => throw new RuntimeException("no kind of case {$case}"),
        };
    }

    /** The application server key of `vapid/key/`'s key. */
    private static function key(Input $input): string
    {
        $key = $input->text('form') === 'pair'
            ? self::pair($input->object('written'))
            : VapidKey::of(KeyAnswers::privateRead($input));
        $again = VapidKey::of($key->private());
        \assert($again->public()->equals($key->public()), 'a key is the same once read again');

        return $key->applicationServerKey();
    }

    /** The VAPID key of the pair `written`. */
    private static function pair(Input $written): VapidKey
    {
        return VapidKey::fromBase64url($written->text('public'), new Secret($written->text('private')));
    }

    /**
     * The header and the claims of `vapid/token/`'s token, once its signature holds by the key's
     * public half and its `Authorization` value carries it.
     *
     * @return array{header: string, claims: string}
     */
    private static function token(Input $input): array
    {
        $key = $input->object('key');
        $written = [$key->text('public'), $key->text('private')];
        [$audience, $subject] = [$input->text('audience'), $input->text('subject')];
        $now = new DateTimeImmutable($input->text('now'));
        $lifetime = $input->has('lifetime') ? $input->number('lifetime') : null;

        $key = VapidKey::fromBase64url($written[0], new Secret($written[1]));
        $claims = VapidClaims::of($audience, Subject::of($subject), $now, $lifetime);
        $token = Vapid::token($key, $claims);
        $read = Compact::read($token->expose());
        $holds = static fn(string $message): bool => Verifier::verify(
            Algorithm::EcdsaP256Sha256,
            $key->public(),
            $message,
            $read->signature(),
        );
        \assert($holds($read->signingInput()) && !$holds('another message'), 'the signature is the key\'s');
        $authorization = Vapid::authorization($token, $key);
        $server = $key->applicationServerKey();
        \assert($authorization->expose() === "vapid t={$token->expose()}, k={$server}", 'it carries the token');
        \assert((string) $authorization === "vapid t=[REDACTED], k={$server}", 'as a secret');
        [$header, $payload] = explode('.', $read->signingInput());

        return ['header' => Decoded::base64url($header), 'claims' => Decoded::base64url($payload)];
    }

}
