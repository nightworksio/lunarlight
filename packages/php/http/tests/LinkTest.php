<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\Link;
use Lunarlight\Http\LinkError;
use Lunarlight\Http\LinkFault;
use Lunarlight\Http\Response;
use PHPUnit\Framework\TestCase;

final class LinkTest extends TestCase
{
    public function testALinkIsItsTargetItsRelationsAndItsParameters(): void
    {
        [$first, $second] = Link::parse('<a?x=1>; rel="next prev"; REL=last; Anchor=b; title="t", <c>');
        self::assertSame('a?x=1', $first->target()->expose());
        self::assertSame('[REDACTED]', $first->target()->redacted());
        self::assertSame(['next', 'prev'], $first->relations());
        self::assertTrue($first->is('NEXT'));
        self::assertFalse($first->is('last'));
        self::assertSame('next prev', $first->parameter('Rel')?->expose());
        $anchor = $first->parameter('anchor');
        self::assertNotNull($anchor);
        self::assertSame(['b', '[REDACTED]'], [$anchor->expose(), $anchor->redacted()]);
        self::assertSame('t', $first->parameter('title')?->redacted());
        self::assertNull($first->parameter('type'));
        self::assertSame(['rel', 'rel', 'anchor', 'title'], array_column($first->parameters(), 0));
        self::assertSame([], $second->relations());
    }

    public function testEachFaultIsNamedAndSaysNothingOfTheField(): void
    {
        foreach ([
            ['<' . str_repeat('a', Link::MOST_BYTES) . '>', LinkFault::TooLong, 'its links are longer than are read'],
            [
                implode(',', array_fill(0, Link::MOST_LINKS + 1, '<a>')),
                LinkFault::TooMany,
                'it has more links, or parameters on a link, than are read',
            ],
            [
                '<a>' . str_repeat('; x', Link::MOST_PARAMETERS + 1),
                LinkFault::TooMany,
                'it has more links, or parameters on a link, than are read',
            ],
            ['<secret', LinkFault::Malformed, 'its links are not written as RFC 8288 says'],
        ] as [$text, $fault, $says]) {
            try {
                Link::parse($text);
                self::fail($text);
            } catch (LinkError $error) {
                self::assertSame([$fault, $fault->value, $says], [$error->fault, $error->kind, $error->getMessage()]);
            }
        }
        foreach ([
            "<a\u{a0}b>",
            "<\xff>",
            "<a>; t=\"\xff\"",
            'ab>',
            '<',
            "<a>; t=\"\u{85}\"",
            "<a>; t=\"\\\n\"",
        ] as $text) {
            try {
                Link::parse($text);
                self::fail($text);
            } catch (LinkError $error) {
                self::assertSame('malformed', $error->kind, $text);
            }
        }
    }

    public function testSpacesStandAroundAParametersEqualsSignAndAfterALink(): void
    {
        [$link, $next] = Link::parse('<a> ; x = 1 ;y= "2", <>');
        self::assertSame(
            [['x', '1'], ['y', '2']],
            array_map(
                static fn(array $parameter): array => [$parameter[0], $parameter[1]->expose()],
                $link->parameters(),
            ),
        );
        self::assertSame('', $next->target()->expose());
    }

    public function testAQuotedValueHoldsAnyCharacterButAControlOne(): void
    {
        self::assertSame(
            "\u{20ac}\t\"",
            Link::parse("<a>; title=\"\u{20ac}\t\\\"\"")[0]->parameter('title')?->expose(),
        );
    }

    public function testAResponsesLinksAreAllItsLinkFieldsAsOneList(): void
    {
        $links = new Response(200, [['link', '<a>; rel=next'], ['Other', 'x'], ['LINK', '<b>']], '')->links();
        self::assertSame(['a', 'b'], array_map(static fn(Link $link): string => $link->target()->expose(), $links));
        self::assertSame([], new Response(200, [], '')->links());
    }
}
