<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\Crypto\Bundling;
use Lunarlight\Crypto\Certificate;
use Lunarlight\Crypto\OldAlgorithm;
use Lunarlight\Crypto\Pkcs12;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\Unbundling;
use Lunarlight\Secret\Secret;
use Random\Randomizer;

/**
 * What `Lunarlight\Crypto\Pkcs12` answers the vectors of `pkcs12/` and `pkcs12-read/`, as the crate's
 * own runner answers them: a bundle read by the password and what the case allows, and a bundle
 * written under a bundling held to the floor unless the case says `below_floor`, its salts and IVs
 * drawn from the bytes the case hands over, in base64.
 */
final class Pkcs12Answers
{
    /** The kinds of case answered here, by how a case's name starts. */
    public const array KINDS = ['pkcs12/', 'pkcs12-read/'];

    /** What the case `case` of one of {@see self::KINDS} answers. */
    public static function answer(string $case, Input $input): mixed
    {
        return str_starts_with($case, 'pkcs12-read/') ? self::read($input) : self::written($input);
    }

    /**
     * What a case of `pkcs12-read/` answers: the key's PKCS#8 and the certificates, in base64.
     *
     * @return array{key: ?string, certificates: list<string>}
     */
    private static function read(Input $input): array
    {
        $unbundling = Unbundling::of(new Secret($input->text('password')));
        if ($input->has('allowed')) {
            $unbundling = $unbundling->allowing(array_map(OldAlgorithm::from(...), $input->texts('allowed')));
        }
        if ($input->has('iterations')) {
            $unbundling = $unbundling->within($input->number('iterations'));
        }
        $read = Pkcs12::unbundled(new Secret(Decoded::base64($input->text('bundle'))), $unbundling);
        $key = $read->key();

        return [
            'key' => $key === null ? null : base64_encode($key->exposePkcs8()),
            'certificates' => array_map(
                static fn(Certificate $held): string => base64_encode($held->der()),
                $read->certificates(),
            ),
        ];
    }

    /** What a case of `pkcs12/` answers: the bundle, in base64. */
    private static function written(Input $input): string
    {
        $certificate = Certificate::read(Decoded::base64($input->text('certificate')));
        $key = PrivateKey::fromPkcs8(new Secret(Decoded::base64($input->text('key'))));
        $bundling = Bundling::of(new Secret($input->text('password')));
        if ($input->has('name')) {
            $bundling = $bundling->named($input->text('name'));
        }
        if ($input->has('iterations')) {
            $bundling = $bundling->iterated($input->number('iterations'));
        }
        if ($input->has('below_floor') && $input->any('below_floor') === true) {
            $bundling = $bundling->belowFloor();
        }
        $random = new Randomizer(new Handed(Decoded::hex($input->text('drawn'))));

        return base64_encode(Pkcs12::bundled($certificate, $key, $bundling, $random)->expose());
    }
}
