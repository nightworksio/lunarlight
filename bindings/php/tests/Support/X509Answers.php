<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use DateTimeImmutable;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Attribute;
use Lunarlight\Crypto\Certificate;
use Lunarlight\Crypto\Check;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\Der;
use Lunarlight\Crypto\DerReader;
use Lunarlight\Crypto\Extension;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\Name;
use Lunarlight\Crypto\Named;
use Lunarlight\Crypto\Purpose;
use Lunarlight\Crypto\Reading;
use Lunarlight\Crypto\SelfSigned;
use Lunarlight\Crypto\Tag;
use Lunarlight\Crypto\Verifier;
use RuntimeException;

/**
 * What the classes of `Lunarlight\Crypto\` answer the vectors of `x509/read/`, `x509/chain/`,
 * `x509/make/` and `x5c/`, as the crate's own runner answers them: a certificate is read back as the
 * DER it was read from, each extension is found by its type, a certificate made reads back as it was
 * made, and its signature holds by its key over its signed part and no other message.
 */
final class X509Answers
{
    /** The kinds of case answered here, by how a case's name starts. */
    public const array KINDS = ['x509/read/', 'x509/chain/', 'x509/make/', 'x5c/'];

    /** What the case `case` of one of {@see self::KINDS} answers. */
    public static function answer(string $case, Input $input): mixed
    {
        return match (true) {
            str_starts_with($case, 'x509/read/') => self::read($input),
            str_starts_with($case, 'x509/chain/') => self::chain($input),
            str_starts_with($case, 'x509/make/') => self::make($input),
            str_starts_with($case, 'x5c/') => self::chained($input),
            default => throw new RuntimeException("no kind of case {$case}"),
        };
    }

    /** What `x5c/` answers: the key's own certificate, once the token's chain vouches for its key. */
    private static function chained(Input $input): string
    {
        $algorithm = KeyAnswers::algorithm($input->text('algorithm'));
        $check = new Check(self::certificates($input->list('roots')), self::now($input));

        return base64_encode(Compact::read($input->text('token'))->verifyChained($algorithm, $check)->der());
    }

    /**
     * What `x509/read/` answers of the certificate it reads.
     *
     * @return array<string, mixed>
     */
    private static function read(Input $input): array
    {
        $der = Decoded::base64($input->text('der'));
        $reading = $input->has('reading') ? Reading::from($input->text('reading')) : null;
        $read = Certificate::read($der, $reading);
        \assert($read->der() === $der, 'a certificate is the DER it was read from');
        if ($reading === null) {
            \assert(Certificate::read($der, Reading::Lenient)->der() === $der, 'a lenient reading is the default');
        }
        foreach ($read->extensions() as $extension) {
            \assert($read->extension($extension->oid())?->value() === $extension->value(), 'found by its type');
        }
        $constraints = $read->basicConstraints();

        return [
            'version' => $read->version(),
            'serial' => ($read->negativeSerial() ? '-' : '') . bin2hex($read->serial()),
            'issuer' => self::attributes($read->issuer()),
            'subject' => self::attributes($read->subject()),
            'not_before' => $read->notBefore(),
            'not_after' => $read->notAfter(),
            'key' => base64_encode($read->key()->toSpki()),
            'extensions' => array_map(
                static fn(Extension $extension): array => [
                    $extension->oid(),
                    $extension->critical(),
                    bin2hex($extension->value()),
                ],
                $read->extensions(),
            ),
            'basic_constraints' => $constraints === null ? null : [
                'authority' => $constraints->authority(),
                'longest_path' => $constraints->longestPath(),
            ],
            'may_sign_certificates' => $read->maySignCertificates(),
            'purposes' => $read->purposes(),
        ];
    }

    /**
     * The attributes of `name`, each `[type, text]`.
     *
     * @return list<array{string, ?string}>
     */
    private static function attributes(Name $name): array
    {
        return array_map(
            static fn(Attribute $attribute): array => [$attribute->oid(), $attribute->text()],
            $name->attributes(),
        );
    }

    /** What `x509/chain/` answers: true, where the chain vouches for its key. */
    private static function chain(Input $input): bool
    {
        $check = new Check(self::certificates($input->list('roots')), self::now($input));
        if ($input->has('accepted')) {
            $check = $check->accepting(array_map(
                static fn(mixed $name): Algorithm => KeyAnswers::algorithm(\is_string($name) ? $name : ''),
                $input->list('accepted'),
            ));
        }
        if ($input->has('keys_dates') && $input->any('keys_dates') === false) {
            $check = $check->ignoringTheKeysDates();
        }
        $check->verify(self::certificates($input->list('chain')));

        return true;
    }

    /**
     * What `x509/make/` answers: the certificate's signed part, and its signature where it is not
     * drawn, which is where it is ECDSA's. It reads back as it was made, and its signature holds by its
     * key over its signed part alone.
     *
     * @return array{signed: string, signature: ?string}
     */
    private static function make(Input $input): array
    {
        // Every part is read before any is asked, so a refusal leaves nothing of the case unread.
        $names = array_map(
            static fn(Input $written): array => $written->has('dns')
                ? [$written->text('dns'), null]
                : [null, Decoded::hex($written->text('address'))],
            $input->objects('names'),
        );
        $common = $input->maybe('common_name');
        $dates = $input->has('not_before') ? [$input->number('not_before'), $input->number('not_after')] : null;
        $purposes = $input->has('purposes') ? array_map(Purpose::from(...), $input->texts('purposes')) : null;
        $algorithm = $input->has('algorithm') ? KeyAnswers::algorithm($input->text('algorithm')) : null;
        $key = Jwk::read(json_encode($input->any('key'), JSON_THROW_ON_ERROR))->private()
            ?? throw new RuntimeException('a key that makes a certificate is private');

        $asked = SelfSigned::of(array_map(
            static fn(array $named): Named => $named[0] !== null
                ? Named::dns($named[0])
                : Named::address($named[1] ?? ''),
            $names,
        ));
        if ($common !== null) {
            $asked = $asked->withCommonName($common);
        }
        if ($dates !== null) {
            $asked = $asked->holding(...$dates);
        }
        if ($purposes !== null) {
            $asked = $asked->forPurposes($purposes);
        }
        if ($algorithm !== null) {
            $asked = $asked->signedUnder($algorithm);
        }
        $made = $asked->sign($key);
        \assert($made->key()->equals($key->public()), 'the certificate is made for the key');
        \assert(Certificate::read($made->der())->der() === $made->der(), 'it reads back as it was made');
        [$sequence, $bits] = [Tag::fromByte(0x30) ?? self::none(), Tag::fromByte(0x03) ?? self::none()];
        $whole = new DerReader(Der::whole($made->der(), $sequence) ?? self::none());
        $signed = $whole->any()?->encoded() ?? self::none();
        $algorithm = $whole->element($sequence);
        \assert($algorithm !== null, 'the algorithm follows the signed part');
        $written = Der::bits($whole->element($bits) ?? self::none()) ?? self::none();
        $under = $made->signedWith($made->key()) ?? self::none();
        $curve = $key->kind()->curve();
        $signature = $curve === null ? $written : $curve->signatureFromDer($written) ?? self::none();
        \assert(Verifier::verify($under, $made->key(), $signed, $signature), 'its signature holds');
        \assert(!Verifier::verify($under, $made->key(), 'another message', $signature), 'and over it alone');

        return [
            'signed' => base64_encode($signed),
            'signature' => $key->kind() === KeyKind::EcP256 || $key->kind() === KeyKind::EcP384
                ? null
                : base64_encode($written),
        ];
    }

    /**
     * The certificates `list` holds, each in base64.
     *
     * @param list<mixed> $list
     * @return list<Certificate>
     */
    private static function certificates(array $list): array
    {
        return array_map(
            static fn(mixed $written): Certificate => Certificate::read(
                Decoded::base64(\is_string($written) ? $written : ''),
            ),
            $list,
        );
    }

    /** The moment a case checks at, in seconds since the Unix epoch. */
    private static function now(Input $input): DateTimeImmutable
    {
        return new DateTimeImmutable('@' . $input->number('now'));
    }

    /** That a part every certificate made here has is missing. */
    private static function none(): never
    {
        throw new RuntimeException('a certificate made here has every part');
    }
}
