<?php

declare(strict_types=1);

namespace Lunarlight\Bytes\Tests;

use Lunarlight\Bytes\Form;
use PHPUnit\Framework\TestCase;

final class FormTest extends TestCase
{
    public function testTheFieldsAreReadInTheOrderTheyAreWritten(): void
    {
        self::assertSame([['b', '2'], ['a', '1'], ['b', '3']], Form::fields('b=2&a=1&b=3'));
        self::assertSame(
            [['a[]', '1'], ['a.b', '2'], ['a b', '3']],
            Form::fields('a[]=1&a.b=2&a+b=3'),
            'under the names they were sent with',
        );
    }

    public function testAFieldIsANameAndWhatFollowsTheFirstEqualsSign(): void
    {
        self::assertSame(
            [['a', 'b c'], ['d', ''], ['e', "A%zz%4"], ['', 'f'], ['g', "\u{FFFD}"], ['h', 'a=b'], ['i', '']],
            Form::fields('a=b+c&&d&e=%41%zz%4&=f&g=%ff&h=a=b&i='),
        );
        self::assertSame([], Form::fields(''));
        self::assertSame([], Form::fields('&&'));
        self::assertSame([['=', '']], Form::fields('%3D'), 'an equals sign that was encoded separates nothing');
        self::assertSame([["a\u{FFFD}", 'é+']], Form::fields('a%C3=%C3%A9%2B'));
    }
}
