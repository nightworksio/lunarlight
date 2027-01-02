<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Closure;
use DateTimeImmutable;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\AlternativeName;
use Lunarlight\Crypto\Attribute;
use Lunarlight\Crypto\Authority;
use Lunarlight\Crypto\Certificate;
use Lunarlight\Crypto\Check;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\Der;
use Lunarlight\Crypto\DerReader;
use Lunarlight\Crypto\Extension;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\Name;
use Lunarlight\Crypto\Named;
use Lunarlight\Crypto\NameKind;
use Lunarlight\Crypto\Network;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Crypto\Purpose;
use Lunarlight\Crypto\Reading;
use Lunarlight\Crypto\RevocationList;
use Lunarlight\Crypto\SelfSigned;
use Lunarlight\Crypto\SelfSignedAuthority;
use Lunarlight\Crypto\Tag;
use Lunarlight\Crypto\Verifier;
use RuntimeException;

/**
 * What the classes of `Lunarlight\Crypto\` answer the vectors of `x509/read/`, `x509/chain/`,
 * `x509/list/`, `x509/points/`, `x509/names/`, `x509/make/`, `x509/issue/`,
 * `x509/authority/` and `x5c/`, as the crate's own runner answers them: a certificate is read back
 * as the DER it was read from, each extension is found by its type, a certificate made reads back
 * as it was made, and its signature holds by the key that signed it over its signed part and no
 * other message.
 */
final class X509Answers
{
    /** The kinds of case answered here, by how a case's name starts. */
    public const array KINDS = [
        'x509/read/',
        'x509/chain/',
        'x509/list/',
        'x509/points/',
        'x509/names/',
        'x509/make/',
        'x509/issue/',
        'x509/authority/',
        'x5c/',
    ];

    /** What the case `case` of one of {@see self::KINDS} answers. */
    public static function answer(string $case, Input $input): mixed
    {
        return match (true) {
            str_starts_with($case, 'x509/read/') => self::read($input),
            str_starts_with($case, 'x509/chain/') => self::chain($input),
            str_starts_with($case, 'x509/list/') => self::list($input),
            str_starts_with($case, 'x509/points/') => self::points($input),
            str_starts_with($case, 'x509/names/') => self::names($input),
            str_starts_with($case, 'x509/make/') => self::make($input),
            str_starts_with($case, 'x509/issue/') => self::issue($input),
            str_starts_with($case, 'x509/authority/') => self::owned($input),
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
        if ($input->has('roots_dates') && $input->any('roots_dates') === false) {
            $check = $check->ignoringTheRootsDates();
        }
        if ($input->has('ends') && $input->any('ends') === false) {
            $check = $check->ignoringExpiry();
        }
        if ($input->has('lists')) {
            $check = $check->against(array_map(
                static fn(string $der): RevocationList => RevocationList::read(Decoded::base64($der)),
                $input->texts('lists'),
            ));
        }
        $check->verify(self::certificates($input->list('chain')));

        return true;
    }

    /**
     * What `x509/list/` answers of the revocation list it reads.
     *
     * @return array<string, mixed>
     */
    private static function list(Input $input): array
    {
        $read = RevocationList::read(Decoded::base64($input->text('der')));

        return [
            'issuer' => self::attributes($read->issuer()),
            'this_update' => $read->thisUpdate(),
            'next_update' => $read->nextUpdate(),
            'understood' => $read->understood(),
            'revoked' => $read->count(),
        ];
    }

    /**
     * What `x509/points/` answers: where the certificate's issuer publishes its whole list.
     *
     * @return list<string>
     */
    private static function points(Input $input): array
    {
        return Certificate::read(Decoded::base64($input->text('der')))->revocationPoints();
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
        $asked = self::asked($input);
        $key = self::key($input, 'key');
        $made = $asked()->sign($key);
        \assert($made->key()->equals($key->public()), 'the certificate is made for the key');

        return self::signed($made, $key->public());
    }

    /**
     * What `x509/issue/` answers, as `x509/make/` does of a certificate its own key signed. It is a
     * chain of itself to the authority alone.
     *
     * @return array{signed: string, signature: ?string}
     */
    private static function issue(Input $input): array
    {
        $asked = self::asked($input);
        $key = self::key($input, 'authority_key');
        $certified = PublicKey::fromSpki(Decoded::base64($input->text('key')));
        $holder = Certificate::read(Decoded::base64($input->text('authority')));
        $wanted = $asked();
        $issued = Authority::of($holder, $key)->issue($wanted, $certified);
        \assert($issued->key()->equals($certified), 'the certificate is issued for the key');
        // It is checked at its own first second, which may be before the authority's.
        new Check([$holder], new DateTimeImmutable('@' . $issued->notBefore()))
            ->ignoringTheRootsDates()
            ->verify([$issued]);

        return self::signed($issued, $holder->key());
    }

    /**
     * What `x509/authority/` answers, as `x509/make/` does of a certificate for a key. It is an
     * authority a certificate is issued under.
     *
     * @return array{signed: string, signature: ?string}
     */
    private static function owned(Input $input): array
    {
        // Every part is read before any is asked, so a refusal leaves nothing of the case unread.
        $key = self::key($input, 'key');
        $name = $input->text('common_name');
        $networks = array_map(
            static fn(Input $written): array => [
                (string) inet_pton($written->text('address')),
                $written->number('bits'),
            ],
            $input->has('networks') ? $input->objects('networks') : [],
        );
        $purposes = $input->has('purposes') ? array_map(Purpose::from(...), $input->texts('purposes')) : null;
        $permitted = $input->any('permitted') === null ? null : $input->texts('permitted');
        $longest = $input->has('path_length') ? $input->number('path_length') : null;
        $dates = $input->has('not_before') ? [$input->number('not_before'), $input->number('not_after')] : null;
        $algorithm = $input->has('algorithm') ? KeyAnswers::algorithm($input->text('algorithm')) : null;

        $networks = array_map(static fn(array $network): Network => Network::of(...$network), $networks);
        $asked = $permitted === null
            ? SelfSignedAuthority::ofAnyName($name)
            : SelfSignedAuthority::permitting($name, $permitted, $networks);
        if ($longest !== null) {
            $asked = $asked->withPathLength($longest);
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
        Authority::of($made, $key);

        return self::signed($made, $key->public());
    }

    /**
     * What `x509/names/` answers: the names the certificate is made out to, each its kind and its
     * value.
     *
     * @return list<array{string, mixed}>
     */
    private static function names(Input $input): array
    {
        return array_map(
            static fn(AlternativeName $name): array => [$name->kind()->value, match ($name->kind()) {
                NameKind::Directory => self::attributes($name->name() ?? self::none()),
                NameKind::Other => [$name->oid(), bin2hex($name->octets() ?? self::none())],
                NameKind::Address, NameKind::X400, NameKind::EdiParty => bin2hex($name->octets() ?? self::none()),
                default => $name->text(),
            }],
            Certificate::read(Decoded::base64($input->text('der')))->alternativeNames(),
        );
    }

    /** The private key the part `name` of a case is, as a JWK. */
    private static function key(Input $input, string $name): PrivateKey
    {
        return Jwk::read(json_encode($input->any($name), JSON_THROW_ON_ERROR))->private()
            ?? throw new RuntimeException('a key that signs a certificate is private');
    }

    /**
     * What a case of `x509/make/` or `x509/issue/` asks for, once it is asked.
     *
     * @return Closure(): SelfSigned
     */
    private static function asked(Input $input): Closure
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

        return static function () use ($names, $common, $dates, $purposes, $algorithm): SelfSigned {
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

            return $algorithm !== null ? $asked->signedUnder($algorithm) : $asked;
        };
    }

    /**
     * The signed part of `made`, and its signature where it is not drawn, which is where it is
     * ECDSA's, once it holds by `key` over the signed part alone.
     *
     * @return array{signed: string, signature: ?string}
     */
    private static function signed(Certificate $made, PublicKey $key): array
    {
        \assert(Certificate::read($made->der())->der() === $made->der(), 'it reads back as it was made');
        [$sequence, $bits] = [Tag::fromByte(0x30) ?? self::none(), Tag::fromByte(0x03) ?? self::none()];
        $whole = new DerReader(Der::whole($made->der(), $sequence) ?? self::none());
        $signed = $whole->any()?->encoded() ?? self::none();
        $algorithm = $whole->element($sequence);
        \assert($algorithm !== null, 'the algorithm follows the signed part');
        $written = Der::bits($whole->element($bits) ?? self::none()) ?? self::none();
        $under = $made->signedWith($key) ?? self::none();
        $curve = $key->kind()->curve();
        $signature = $curve === null ? $written : $curve->signatureFromDer($written) ?? self::none();
        \assert(Verifier::verify($under, $key, $signed, $signature), 'its signature holds');
        \assert(!Verifier::verify($under, $key, 'another message', $signature), 'and over it alone');

        return [
            'signed' => base64_encode($signed),
            'signature' => $curve === null ? base64_encode($written) : null,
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
