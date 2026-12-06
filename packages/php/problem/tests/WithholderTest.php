<?php

declare(strict_types=1);

namespace Lunarlight\Problem\Tests;

use Lunarlight\Secret\Withholder;
use PHPUnit\Framework\TestCase;

/**
 * The withholder is the secret package's, where its own tests are, and it has a name here as
 * the problem crate gives it one.
 */
final class WithholderTest extends TestCase
{
    public function testTheWithholderOfAProblemIsTheSecretPackages(): void
    {
        $named = 'Lunarlight\Problem\Withholder';
        self::assertTrue(class_exists($named), 'the name is found as any class of the package is');
        self::assertTrue(is_a(Withholder::class, $named, true), 'and it is the one class');
        self::assertTrue(is_a($named, Withholder::class, true), 'under either name');
    }
}
