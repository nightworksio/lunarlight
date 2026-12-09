<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Tests;

use Lunarlight\Ci\Ci;
use Lunarlight\Ci\Variables;
use PHPUnit\Framework\TestCase;

/** Each CI is told by the variable it sets in every job, in the order the crate tells them apart. */
final class CiTest extends TestCase
{
    public function testEachCiIsToldByItsOwnVariable(): void
    {
        $marked = [
            'FORGEJO_ACTIONS' => 'true',
            'GITEA_ACTIONS' => 'true',
            'GITHUB_ACTIONS' => 'true',
            'GITLAB_CI' => 'true',
            'BUILDKITE' => 'true',
            'CIRCLECI' => 'true',
            'TF_BUILD' => 'True',
            'BITBUCKET_BUILD_NUMBER' => '7',
            'BUILD_TAG' => 'jenkins-app-7',
        ];
        $told = [];
        foreach ($marked as $name => $value) {
            $told[] = Ci::detect(new Variables([$name => $value]));
        }
        self::assertSame(Ci::cases(), $told);
        self::assertSame(Ci::ForgejoActions, Ci::detect(new Variables($marked)));
    }

    public function testAVariableSetToNothingOrToAnotherWordTellsNoCi(): void
    {
        self::assertNull(Ci::detect(new Variables([])));
        self::assertNull(Ci::detect(new Variables(['GITHUB_ACTIONS' => 'false', 'TF_BUILD' => ''])));
        self::assertNull(new Variables(['A' => ''])->get('A'));
        self::assertNull(new Variables([])->get('A'));
        self::assertSame('b', new Variables(['A' => 'b'])->get('A'));
    }
}
