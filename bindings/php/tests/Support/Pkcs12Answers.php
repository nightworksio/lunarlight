<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\Crypto\Bundling;
use Lunarlight\Crypto\Certificate;
use Lunarlight\Crypto\Pkcs12;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Secret\Secret;
use Random\Randomizer;

/**
 * What `Lunarlight\Crypto\Pkcs12` answers the vectors of `pkcs12/`, as the crate's own runner answers
 * them: a bundle written under a bundling held to the floor unless the case says `below_floor`, its
 * salts and IVs drawn from the bytes the case hands over, and the bundle in base64.
 */
final class Pkcs12Answers
{
    /** The kinds of case answered here, by how a case's name starts. */
    public const array KINDS = ['pkcs12/'];

    /** What a case of `pkcs12/` answers: the bundle, in base64. */
    public static function answer(Input $input): string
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
