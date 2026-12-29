<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Problem;
use Lunarlight\Yaml\Edit;
use Lunarlight\Yaml\Key;
use Lunarlight\Yaml\Limits;
use Lunarlight\Yaml\Mapping;
use Lunarlight\Yaml\MergeKeys;
use Lunarlight\Yaml\Node;
use Lunarlight\Yaml\Options;
use Lunarlight\Yaml\Quoting;
use Lunarlight\Yaml\Reason;
use Lunarlight\Yaml\Sequence;
use Lunarlight\Yaml\Style;
use Lunarlight\Yaml\Yaml;
use Lunarlight\Yaml\YamlError;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/**
 * What each of the extension's yaml classes answers, held to the value: every part of a value
 * read and where it starts, each member of a sequence and a mapping, what each of the options
 * holds and what it changes in a read, and every part of a refusal, each with a value no default
 * holds, so that a method that answered anything else would be told apart.
 */
final class YamlAnswersTest extends TestCase
{
    private const string TEXT = "# settings\nservice: billing-api\nport: 8443\nratio: 2.75\nenabled: false\n"
        . "debug: true\nempty: null\nquoted: \"say hi\"\nnote: |\n  first line\n  second\nhosts:\n"
        . "  - alpha.example\n  - beta.example\n  - gamma.example\nlimits: {cpu: 4, memory: 2048}\n";

    public function testADocumentCountsEachValueWrittenInIt(): void
    {
        self::assertCount(16, Yaml::read(self::TEXT));
        self::assertSame([3, 2], array_map('count', Yaml::readAll("a: 1\nb: 2\n---\n- 7\n")));
    }

    public function testEachValueSaysItsKindAndWhereItStarts(): void
    {
        $root = Yaml::read(self::TEXT)->root();
        $names = ['service', 'port', 'ratio', 'enabled', 'empty', 'quoted', 'note', 'hosts', 'limits'];

        self::assertSame(['mapping', 11], [$root->kind, $root->at]);
        self::assertSame(
            [
                'service' => ['string', 20],
                'port' => ['integer', 38],
                'ratio' => ['float', 50],
                'enabled' => ['bool', 64],
                'empty' => ['null', 89],
                'quoted' => ['string', 102],
                'note' => ['string', 117],
                'hosts' => ['sequence', 150],
                'limits' => ['mapping', 209],
            ],
            array_combine($names, array_map(
                static fn(string $name): array => [$root->get($name)?->kind, $root->get($name)?->at],
                $names,
            )),
        );
    }

    public function testATextValueSaysHowItIsWrittenAndNoOtherDoes(): void
    {
        $root = Yaml::read(self::TEXT)->root();

        self::assertSame(
            [Style::Plain, Style::Double, Style::Literal, null, null, null],
            [
                $root->get('service')?->style,
                $root->get('quoted')?->style,
                $root->get('note')?->style,
                $root->get('port')?->style,
                $root->get('hosts')?->style,
                $root->style,
            ],
        );
    }

    public function testAValueIsWhatItSaysByEachMethod(): void
    {
        $root = Yaml::read(self::TEXT)->root();

        self::assertSame(
            ['billing-api', 8443, 2.75, false, true, "first line\nsecond\n", 'say hi'],
            [
                $root->get('service')?->asString(),
                $root->get('port')?->asInt(),
                $root->get('ratio')?->asFloat(),
                $root->get('enabled')?->asBool(),
                $root->get('debug')?->asBool(),
                $root->get('note')?->asString(),
                $root->get('quoted')?->value(),
            ],
        );
        self::assertSame(
            ['billing-api', 8443, 2.75, false, true, null],
            array_map(
                static fn(string $name): mixed => $root->get($name)?->value(),
                ['service', 'port', 'ratio', 'enabled', 'debug', 'empty'],
            ),
        );
        self::assertSame(
            [true, false, false, false],
            [
                $root->get('empty')?->isNull(),
                $root->get('enabled')?->isNull(),
                $root->get('port')?->isNull(),
                $root->isNull(),
            ],
        );
        self::assertSame(
            [null, null, null, null],
            [
                $root->get('port')?->asBool(),
                $root->get('service')?->asInt(),
                $root->get('port')?->asFloat(),
                $root->get('port')?->asString(),
            ],
        );
    }

    public function testAValueIsFoundByEachKeyAndIndexOnTheWayToIt(): void
    {
        $root = Yaml::read(self::TEXT)->root();
        $hosts = $root->get('hosts');

        self::assertSame(
            ['alpha.example', 'gamma.example', 2048],
            [
                $hosts?->item(0)?->asString(),
                $hosts?->item(2)?->asString(),
                $root->get('limits')?->get('memory')?->asInt(),
            ],
        );
        self::assertSame(
            [null, null, null, null],
            [$hosts?->item(3), $hosts?->get('alpha.example'), $root->get('service')?->get('x'), $root->item(0)],
        );
    }

    public function testASequenceHandsEachOfItsItems(): void
    {
        $hosts = Yaml::read(self::TEXT)->root()->get('hosts')?->value();
        self::assertInstanceOf(Sequence::class, $hosts);

        self::assertCount(3, $hosts);
        self::assertSame(['beta.example', 170], [$hosts->get(1)?->asString(), $hosts->get(1)?->at]);
        self::assertNull($hosts->get(3));
        self::assertSame(
            [['alpha.example', 152], ['beta.example', 170], ['gamma.example', 187]],
            array_map(static fn(Node $item): array => [$item->asString(), $item->at], $hosts->items()),
        );
    }

    public function testAMappingHandsEachOfItsMembers(): void
    {
        $limits = Yaml::read(self::TEXT)->root()->get('limits')?->value();
        self::assertInstanceOf(Mapping::class, $limits);

        self::assertCount(2, $limits);
        self::assertSame([4, null], [$limits->get('cpu')?->asInt(), $limits->get('gpu')]);
        self::assertSame(
            [['cpu', 210, 4], ['memory', 218, 2048]],
            array_map(
                static fn(array $member): array => [$member[0]->name(), $member[0]->at, $member[1]->asInt()],
                $limits->members(),
            ),
        );
        $root = Yaml::read(self::TEXT)->root()->value();
        self::assertInstanceOf(Mapping::class, $root);
        self::assertCount(10, $root);
        $keys = array_map(static fn(array $member): Key => $member[0], $root->members());
        self::assertSame(['service', 11], [$keys[0]->name(), $keys[0]->at]);
        self::assertSame(['limits', 201], [$keys[9]->name(), $keys[9]->at]);
    }

    public function testATaggedValueSaysItsTagAndWhereItsOwnTextStarts(): void
    {
        $text = "a: 1\nsecret: &pass !vault db-pass-7\n";
        $secret = Yaml::read($text, new Options()->tags(true))->root()->get('secret');

        self::assertSame(['!vault', 'db-pass-7', 13], [$secret?->tag, $secret?->asString(), $secret?->at]);
        self::assertSame(26, $secret?->textAt($text));
        self::assertNull(Yaml::read($text, new Options()->tags(true))->root()->get('a')?->tag);
    }

    public function testOptionsHoldWhatEachMethodSetsAndKeepTheRest(): void
    {
        $limits = new Limits()->bytes(65_000)->depth(17);
        $set = new Options()->values(12_345)->tags(true)->mergeKeys(MergeKeys::Plain)
            ->quoting(Quoting::Yaml11)->limits($limits);

        self::assertSame([65_000, 17], [$limits->mostBytes(), $limits->mostDepth()]);
        self::assertSame(
            [65_000, 17, 12_345, true, MergeKeys::Plain, Quoting::Yaml11],
            self::held($set),
        );
        $deep = new Limits()->depth(17);
        $large = new Limits()->bytes(65_000);
        self::assertSame(
            [Limits::MOST_BYTES, 17, 65_000, Limits::MOST_DEPTH],
            [$deep->mostBytes(), $deep->mostDepth(), $large->mostBytes(), $large->mostDepth()],
        );
        $kept = $set->values(4321)->tags(false)->mergeKeys(MergeKeys::Refused)->quoting(Quoting::Core);
        self::assertSame(
            [65_000, 17, 4321, false, MergeKeys::Refused, Quoting::Core],
            self::held($kept),
        );
    }

    /** @return list<bool|int|MergeKeys|Quoting> */
    private static function held(Options $options): array
    {
        return [
            $options->limits->mostBytes(),
            $options->limits->mostDepth(),
            $options->values,
            $options->tags,
            $options->mergeKeys,
            $options->quoting,
        ];
    }

    public function testATextIsQuotedForTheReadersTheOptionsName(): void
    {
        $quoted = new Options()->quoting(Quoting::Yaml11);

        $plain = Edit::read("a: b\n");
        $plain->set(['a'], 'no');
        self::assertSame("a: no\n", $plain->text());
        $file = Edit::read("a: b\n", $quoted);
        $file->set(['a'], 'no');
        self::assertSame("a: 'no'\n", $file->text());
        $file = Edit::read("a: b\n", $quoted);
        $file->put(['on'], '1:30');
        self::assertSame("a: b\n'on': '1:30'\n", $file->text());
        self::assertSame('no', Yaml::read('a: no', $quoted)->root()->get('a')?->asString());
    }

    public function testATextSetOverABlockIsABlockOfTheSameMark(): void
    {
        $literal = Edit::read("a: |\n  b\n");
        $literal->set(['a'], "c\nd");
        self::assertSame("a: |-\n  c\n  d\n", $literal->text());
        $folded = Edit::read("a: >\n  b\n");
        $folded->set(['a'], "c\nd");
        self::assertSame("a: >-\n  c\n\n  d\n", $folded->text());
    }

    public function testEachOptionChangesWhatIsRead(): void
    {
        $merged = "base: &b {x: 1}\nchild:\n  <<: *b\n";

        self::assertSame(
            'mapping',
            Yaml::read($merged, new Options()->mergeKeys(MergeKeys::Plain))->root()->get('child')?->get('<<')?->kind,
        );
        self::assertSame(['merge_key', 25], self::reasonAndAt(static fn(): mixed => Yaml::read($merged)));
        self::assertSame('7', Yaml::read('a: !int 7', new Options()->tags(true))->root()->get('a')?->asString());
        self::assertSame('tag', self::refused(static fn(): mixed => Yaml::read('a: !int 7'))->kind());
    }

    public function testARefusalHoldsEachBoundTheTextPassed(): void
    {
        $bytes = new Options()->limits(new Limits()->bytes(9));
        $depth = new Options()->limits(new Limits()->depth(3));
        $long = new Options()->limits(new Limits()->bytes(40));
        $refusals = [
            self::refused(static fn(): mixed => Yaml::read("a: 1\nb: 2\n", $bytes)),
            self::refused(static fn(): mixed => Yaml::read("a:\n  b:\n    c: [[1]]\n", $depth)),
            self::refused(static fn(): mixed => Yaml::read("a: [1, 2, 3]\nb: [4, 5]\n", new Options()->values(5))),
            self::refused(static fn(): mixed => Yaml::read("a: &x abcdefghij\nb: [*x, *x, *x, *x]\n", $long)),
        ];

        self::assertSame(
            [
                [Reason::TooLarge, 'too_large', 9],
                [Reason::TooDeep, 'too_deep', 3],
                [Reason::TooMany, 'too_many', 5],
                [Reason::TooLong, 'too_long', 40],
            ],
            array_map(
                static fn(YamlError $refused): array => [$refused->reason, $refused->kind(), $refused->limit],
                $refusals,
            ),
        );
    }

    public function testARefusalSaysWhereItIsAndWhy(): void
    {
        $refused = self::refused(static fn(): mixed => Yaml::read("a: 1\nb: 2\nc: 3\nb: 4\n"));

        self::assertSame(
            [Reason::DuplicateKey, Reason::DuplicateKey, 'duplicate_key', 15, 4, null],
            [
                $refused->reason,
                $refused->reason(),
                $refused->kind(),
                $refused->at,
                $refused->textLine,
                $refused->limit,
            ],
        );
        self::assertSame('line 4: a mapping has a key twice', $refused->getMessage());
        $explained = self::explained(
            $refused,
            Code::declare('ACME_E0042', 422, 'No settings', 'Send them again.', 'https://acme.example/errors'),
        );
        self::assertSame(
            ['ACME_E0042', 'line 4: a mapping has a key twice'],
            [$explained->code->code, $explained->detail()],
        );
    }

    /** @return array{string, int} */
    private static function reasonAndAt(Closure $call): array
    {
        $refused = self::refused($call);

        return [$refused->kind(), $refused->at];
    }

    /** `error`, explained as the problem `code`, through the interface alone. */
    private static function explained(Explain $error, Code $code): Problem
    {
        return $error->explain($code);
    }

    /** @param Closure(): mixed $call */
    private static function refused(Closure $call): YamlError
    {
        try {
            $call();
        } catch (YamlError $refused) {
            return $refused;
        }

        throw new RuntimeException('it was read');
    }
}
