<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Redact\Internal\Fields;
use Lunarlight\Redact\Keys;
use PHPUnit\Framework\TestCase;

final class FieldsTest extends TestCase
{
    public function testAValueIsFoundHoweverItIsWritten(): void
    {
        foreach ([
            // Joined.
            ['password=hunter2', ['hunter2']],
            ['a=b&token=x%20y&password=z;w', ['x%20y', 'z']],
            ['https://h/p?token=abc#x "', ['abc#x']],
            ['\\npassword=a\\b\\nnext', ['a\\b']],
            ['%26token=abc', ['abc']],
            ['user[password]=abc', ['abc']],
            // Quoted.
            ['password: "a \\" b", x', ['a \\" b']],
            ['password = \'a b\'', ['a b']],
            ['{"token":"a","password":"b', ['a', 'b']],
            ['{\\"token\\":\\"a\\\\\\"b\\",\\"x\\":1}', ['a\\\\\\"b']],
            ['{\\\\\\"token\\\\\\":\\\\\\"a\\\\\\",\\\\\\"x\\\\\\":1}', ['a']],
            // Under a quoted key.
            ['{"token":12,"x":1}', ['12']],
            ['{"token":null}', ['null']],
            ['{"token":["a",["b"]],"x":1}', ['["a",["b"]]']],
            ['{"token":{"a":{"b":1}},"x":1}', ['{"a":{"b":1}}']],
            ['[password] => hunter2', ['hunter2']],
            // Lists and objects, however deep, and cut short.
            ['{"token":{"a":[{"b":{"c":"}"}}]},"x":1}', ['{"a":[{"b":{"c":"}"}}]}']],
            ['{"token":["a\\"]","b"],"x":1}', ['["a\\"]","b"]']],
            ['{"token":["a\\\\"],"x":["b"]}', ['["a\\\\"]']],
            ['{"token":{"a":{"b":1},', ['{"a":{"b":1},']],
            ['"{\\"token\\":{\\"a\\":\\"it\'s\\\\\\"}\\"},\\"x\\":1}"', ['{\\"a\\":\\"it\'s\\\\\\"}\\"}']],
            ['{"body":"{\\"token\\":{\\"a\\":[1","x":"y"}', ['{\\"a\\":[1']],
            ['token={\'a\': [\'b c\']} x', ['{\'a\': [\'b c\']}']],
            ['password: {a: b, c: d} x', ['{a: b, c: d}']],
            // A header, whatever its scheme.
            ['Authorization: Bearer abc then', ['Bearer abc']],
            ['authorization: Token abc then', ['Token abc']],
            ['Authorization: Whatever abc', ['Whatever abc']],
            ['Authorization: Whatever a1 then', ['Whatever a1']],
            ['Proxy-Authorization: My abc then', ['My abc']],
            ['Authorization: abc', ['abc']],
            [
                'Authorization: Digest username="a b", nonce=c, response="d" then',
                ['Digest username="a b", nonce=c, response="d"'],
            ],
            ['Authorization: Digest username="a", response="d e', ['Digest username="a", response="d e']],
            ['-H "Authorization: ApiKey abc=" -H "Accept: x"', ['ApiKey abc=']],
            ['[Authorization] => Token abc', ['Token abc']],
            ['AUTHORIZATION=Token abc', ['Token abc']],
            ['authorization = Token abc', ['Token abc']],
            ['?authorization=abc HTTP/1.1', ['abc']],
            ['authorization=ok user=12', ['ok']],
            ['password= abc==', ['abc==']],
            ['password = a=b', ['a=b']],
            // A key that is a word as well.
            ['dek=abc', ['abc']],
            ['{"dek":"abc"}', ['abc']],
            ['dek: "0a1b2c3d4e5f6a7b"', ['0a1b2c3d4e5f6a7b']],
            ['dek: 0a1b2c3d4e5f6a7b', ['0a1b2c3d4e5f6a7b']],
            // After a colon.
            ['password: hunter2', ['hunter2']],
            ['password: secret, user: me', ['secret']],
            ['password: hunter2 for me', ['hunter2']],
            ['password:secret for me', ['secret']],
            ['api_key: secret for me', ['secret']],
            ['apiKey: secret for me', ['secret']],
            ['cookie: a=b; c=d=; e', ['a=b; c=d=']],
            // An assignment.
            ['password = hunter2', ['hunter2']],
            ['token := abc', ['abc']],
        ] as [$line, $values]) {
            self::assertSame($values, self::found($line), $line);
        }
    }

    public function testWhatIsLongerThanAnyWordIsAValue(): void
    {
        $long = str_repeat('a', 129);
        self::assertSame([$long], self::found("password: {$long} and more"));
        self::assertSame([], self::found('password: ' . substr($long, 1) . ' and more'));
        self::assertSame([$long], self::found("token={$long}"));
        self::assertSame([str_repeat('*', 129)], self::found('token=' . str_repeat('*', 129)));
        self::assertSame([], self::found('token=' . str_repeat('*', 128)));
    }

    public function testAnEscapeBeforeANameIsNotPartOfIt(): void
    {
        foreach (['\npassword', '\rpassword', '\tpassword', '\u0026password', '%26password', 'xpassword '] as $key) {
            self::assertSame($key === 'xpassword ' ? [] : ['b'], self::found("a{$key}=b"), $key);
        }
        self::assertSame(['b'], self::found('\token=b'), 'the escape may be the first letter of the name');
        self::assertSame(['b'], self::found(str_repeat('-', 99) . 'password=b'), 'a name is so long and no longer');
    }

    public function testWhatIsNoValueIsLeft(): void
    {
        foreach ([
            'token=',
            'tokens=512',
            'password= host=localhost',
            'token=&x=1',
            'password=""',
            'password: reset it here',
            'password: you get one',
            'let token = token::new();',
            'if token == other',
            'let token = tokens.next().unwrap();',
            'let token = other;',
            'token = f(x1)',
            'api_key = read the manual',
            'password = $other',
            'token=$TOKEN',
            'token=${TOKEN}',
            'token={token}',
            'token=<your-token>',
            'password=***',
            'password: |',
            'token=None',
            'Token: expired',
            'Authorization: the board has to approve',
            'Authorization: not required',
            'authorization = await header();',
            'Het dek: geverfd',
            'Het dek: 2x geverfd',
            'Het dek: onderhoudswerkzaamheden',
            'x=1',
        ] as $line) {
            self::assertSame([], self::found($line), $line);
        }
    }

    /** @return list<string> */
    private static function found(string $line): array
    {
        $keys = Keys::none()
            ->named('password', 'api_key', 'token', 'cookie', 'authorization', 'proxy_authorization', 'dek');

        return array_map(
            static fn(array $value): string => substr($line, $value[1], $value[2] - $value[1]),
            Fields::found($line, $keys)[0],
        );
    }
}
