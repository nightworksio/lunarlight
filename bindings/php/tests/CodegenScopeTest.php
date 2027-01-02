<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Codegen\Language;
use Lunarlight\Codegen\Place;
use Lunarlight\Codegen\Scope;
use Lunarlight\Named\Casing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ValueError;

/** What a `Lunarlight\Codegen\Scope` says of itself and of a name it numbered, and its bounds. */
final class CodegenScopeTest extends TestCase
{
    public function testAScopeSaysWhatItIsOfAndShowsNoNameItHolds(): void
    {
        $scope = new Scope(Language::Php, Place::Member);
        $scope->reported('pet name', Casing::Camel, 'pet name');

        self::assertSame(
            ['language' => Language::Php, 'place' => Place::Member, 'folds' => false],
            get_object_vars($scope),
        );
        self::assertSame(
            ['language' => Language::Rust, 'place' => Place::Type, 'folds' => true],
            get_object_vars(Scope::folded(Language::Rust, Place::Type)),
        );
    }

    public function testANameNumberedSaysWhatItYieldedTo(): void
    {
        $scope = new Scope(Language::Rust, Place::Member);
        $first = $scope->numbered('user_id', Casing::Snake, 'user-id');
        $second = $scope->numbered('user_id', Casing::Snake, 'userId');

        self::assertSame(['name' => 'user_id', 'wanted' => null, 'first' => null], get_object_vars($first));
        self::assertSame(
            ['name' => 'user_id_2', 'wanted' => 'user_id', 'first' => 'user-id'],
            get_object_vars($second),
        );
    }

    /** @return array<string, array{int, int, int}> */
    public static function noBound(): array
    {
        return ['no names' => [-1, 255, -1], 'no length' => [1024, -1, -1], 'neither' => [-2, -3, -2]];
    }

    #[DataProvider('noBound')]
    public function testABoundBelowZeroIsAValueError(int $names, int $length, int $named): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage("a bound is a whole number from 0, not {$named}");
        new Scope(Language::Rust, Place::Type)->bounded($names, $length);
    }
}
