<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Learned;
use Lunarlight\Redact\Rules;
use Lunarlight\Redact\Shape;
use PHPUnit\Framework\TestCase;
use stdClass;
use TypeError;
use ValueError;

/**
 * What values learned are refused with as they are made, held to the value: a rule that is no
 * shape, and a shape that cannot be made, each refused as a `Redactor` of the same rules is, and
 * rules that hand a value, which only a `Redactor` takes, so that a constructor that let any of
 * them through would be told apart.
 */
final class RedactLearnedAnswersTest extends TestCase
{
    public function testAShapeThatIsNoShapeIsRefusedAsARedactorRefusesIt(): void
    {
        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('a shape was expected');
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        new Learned(8, new Rules(shapes: [new Shape('order', 'ord-[0-9]{6}'), new stdClass()]));
    }

    public function testRulesThatHandAValueAreRefusedAsTheyAreARedactorsAlone(): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage("values handed are a redactor's alone");
        new Learned(8, new Rules(handed: ['shown-1']));
    }

    public function testAShapeThatCannotBeMadeSaysWhichKindOfRuleItIs(): void
    {
        try {
            new Learned(8, new Rules(shapes: [new Shape('broken', '(')]));
            self::fail('values were learned for a rule that cannot be made');
        } catch (InvalidRule $refused) {
            self::assertSame('pattern', $refused->reason);
        }
    }
}
