<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Tests\Support\VectorsTestCase;
use Lunarlight\Yaml\Edit;
use Lunarlight\Yaml\Limits;
use Lunarlight\Yaml\Mapping;
use Lunarlight\Yaml\MergeKeys;
use Lunarlight\Yaml\Node;
use Lunarlight\Yaml\Options;
use Lunarlight\Yaml\Quoting;
use Lunarlight\Yaml\Sequence;
use Lunarlight\Yaml\Tree;
use Lunarlight\Yaml\Yaml;
use Lunarlight\Yaml\YamlError;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;
use stdClass;

/**
 * Every vector under `vectors/yaml/`, answered by the extension's classes as the crate's own runner
 * answers it. A case's kind is told by its directories: `read/` and `stream/` read a text, and
 * `suite/` every document of one, `where/` says where a text is refused, `node/` where the value at
 * a path is written and how, `edit/set/`, `edit/put/` and `edit/put_at/` write a value at a path, and
 * `edit/push/`, `edit/insert_at/` and `edit/remove_at/` edit an item of a sequence; the shapes are written at the
 * head of `crates/lunarlight-yaml/tests/vectors.rs`. Each float a vector expects is written as this
 * runner writes the double it reads as, so that two spellings of one double are one answer.
 */
final class YamlVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'yaml';

    /** The largest integer every reader of JSON reads exactly. */
    private const int SAFE = 9_007_199_254_740_991;

    /**
     * As every runner answers a vector, with each float it expects written as this runner writes
     * the double it reads as.
     */
    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $vector = Vector::read($path);
        $expected = Vector::json(self::expected($vector->expect));
        $answered = Vector::json($this->answer($vector->input));

        self::assertTrue(
            $expected === $answered,
            $expected === $answered ? '' : "{$path}: " . Vector::difference($expected, $answered),
        );
        self::assertSame([], $vector->input->unread(), 'the runner does not know how to read all of it');
    }

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();
        $options = self::options($input);
        $text = $input->text('text');
        try {
            return ['ok' => match (true) {
                str_starts_with($case, 'read/') => self::value(Yaml::read($text, $options)->root()),
                str_starts_with($case, 'stream/'), str_starts_with($case, 'suite/') => array_map(
                    static fn($document): mixed => self::value($document->root()),
                    Yaml::readAll($text, $options),
                ),
                str_starts_with($case, 'where/') => self::where($text, $options),
                str_starts_with($case, 'node/') => self::node($input, $text, $options),
                str_starts_with($case, 'edit/') => self::edited(
                    $input,
                    $case,
                    static fn(): Edit => Edit::read($text, $options),
                ),
                default => throw new RuntimeException("no kind of case {$case}"),
            }];
        } catch (YamlError $error) {
            return ['error' => $error->kind()];
        }
    }

    /**
     * The text of the file `read` reads with the edit `case` names made on it, as `input` asks it.
     * What `input` asks is read first, as a file that is refused ends the case.
     *
     * @param Closure(): Edit $read
     */
    private static function edited(Input $input, string $case, Closure $read): string
    {
        $op = explode('/', $case)[1];
        $path = $input->texts('path');
        if (str_starts_with($case, 'edit/set/')) {
            $file->set($path, self::written($input->any('value')));
        } elseif (str_starts_with($case, 'edit/put/')) {
            $file->put($path, self::written($input->any('value')));
        } elseif (str_starts_with($case, 'edit/put_at/')) {
            $file->putAt($path, $input->number('index'), self::written($input->any('value')));
        } elseif (str_starts_with($case, 'edit/push/')) {
            $file->push($path, self::written($input->any('value')));
        } elseif (str_starts_with($case, 'edit/insert_at/')) {
            $file->insertAt($path, $input->number('index'), self::written($input->any('value')));
        } elseif (str_starts_with($case, 'edit/remove_at/')) {
            $file->removeAt($path, $input->number('index'));
        } else {
            throw new RuntimeException("no kind of edit {$case}");
        }

        return $file->text();
    }

    /** The options a vector reads within. */
    private static function options(Input $input): Options
    {
        $options = new Options();
        if ($input->has('limits')) {
            $bounds = $input->object('limits');
            $limits = new Limits()->bytes($bounds->number('bytes'))->depth($bounds->number('depth'));
            $options = $options->limits($limits)->values($bounds->number('values'));
        }
        $mergeKeys = $input->maybe('merge_keys');
        $options = $mergeKeys === null ? $options : $options->mergeKeys(MergeKeys::from($mergeKeys));
        $quoting = $input->maybe('quoting');
        $options = $quoting === null ? $options : $options->quoting(Quoting::from($quoting));

        return $options->tags($input->any('tags') === true);
    }

    /**
     * The value an edit writes, as a vector writes one: null, a bool, an int, an int past 53 bits
     * as `{"$integer": …}`, text, a text with its tag as `{"$tagged": …}`, an array of values, or a
     * mapping as `{"$mapping": …}`.
     */
    private static function written(mixed $value): bool|int|string|Tree|null
    {
        if (\is_array($value)) {
            return Tree::sequence(array_map(self::written(...), array_values($value)));
        }
        if (!$value instanceof stdClass) {
            if (!\is_null($value) && !\is_bool($value) && !\is_int($value) && !\is_string($value)) {
                throw new RuntimeException('an edit writes no such value');
            }

            return $value;
        }
        $held = (array) $value;
        $tagged = $held['$tagged'] ?? null;
        if (\is_array($tagged)) {
            return Tree::tagged(self::named($tagged[0] ?? null), self::named($tagged[1] ?? null));
        }
        $mapping = $held['$mapping'] ?? null;
        if (\is_array($mapping)) {
            return Tree::mapping(array_map(
                static fn(mixed $member): array => \is_array($member)
                    ? [self::named($member[0] ?? null), self::written($member[1] ?? null)]
                    : throw new RuntimeException('a member is a key and its value'),
                array_values($mapping),
            ));
        }

        return filter_var($held['$integer'] ?? null, FILTER_VALIDATE_INT, FILTER_NULL_ON_FAILURE)
            ?? throw new RuntimeException('an integer is written as text');
    }

    /** `text`, which is a tag, a key or what has a tag. */
    private static function named(mixed $text): string
    {
        return \is_string($text) ? $text : throw new RuntimeException('it is written as text');
    }

    /** @return array<string, mixed> */
    private static function node(Input $input, string $text, Options $options): array
    {
        $node = Yaml::read($text, $options)->root();
        foreach ($input->texts('path') as $step) {
            $node = $node->get($step) ?? (ctype_digit($step) ? $node->item((int) $step) : null)
                ?? throw new RuntimeException("{$step} names no value");
        }

        return [
            'at' => $node->at,
            'text_at' => $node->textAt($text),
            'style' => $node->style?->value,
            'tag' => $node->tag,
        ];
    }

    /** @return array<string, mixed> */
    private static function where(string $text, Options $options): array
    {
        try {
            return ['read' => self::value(Yaml::read($text, $options)->root())];
        } catch (YamlError $error) {
            return ['error' => $error->kind(), 'at' => $error->at, 'line' => $error->textLine];
        }
    }

    /**
     * The value of `node`, as a vector writes one: an integer past what JSON reads exactly as
     * `{"$integer": …}`, a float as `{"$float": …}`, a tagged scalar as `{"$tagged": …}`, and a
     * mapping as an object.
     */
    private static function value(Node $node): mixed
    {
        $value = $node->value();
        if ($node->tag !== null) {
            return ['$tagged' => [$node->tag, $value]];
        }
        if (\is_int($value)) {
            return $value >= -self::SAFE && $value <= self::SAFE ? $value : ['$integer' => (string) $value];
        }
        if (\is_float($value)) {
            return ['$float' => self::float($value)];
        }
        if ($value instanceof Sequence) {
            return array_map(self::value(...), $value->items());
        }
        if (!$value instanceof Mapping) {
            return $value;
        }
        $object = new stdClass();
        foreach ($value->members() as [$key, $item]) {
            $name = $key->name();
            if (str_starts_with($name, '$')) {
                throw new RuntimeException("a vector's document has a key that starts with `$`");
            }
            // A property of PHP cannot begin with U+0000, so it is written as the vectors read it.
            $object->{str_replace("\0", Vector::NUL, $name)} = self::value($item);
        }

        return $object;
    }

    /**
     * A float, as this runner writes one: `nan`, `inf`, `-inf`, or the shortest decimal that reads
     * as the double. `-0` keeps its sign.
     */
    private static function float(float $value): string
    {
        return match (true) {
            is_nan($value) => 'nan',
            $value === INF => 'inf',
            $value === -INF => '-inf',
            default => json_encode($value, JSON_THROW_ON_ERROR | JSON_PRESERVE_ZERO_FRACTION),
        };
    }

    /** `expect` with each `{"$float": text}` in it written as {@see self::float()} writes its double. */
    private static function expected(mixed $expect): mixed
    {
        if (\is_array($expect)) {
            return array_map(self::expected(...), $expect);
        }
        if (!$expect instanceof stdClass) {
            return $expect;
        }
        $fields = (array) $expect;
        if (array_keys($fields) === ['$float']) {
            $written = $fields['$float'];
            if (!\is_string($written)) {
                throw new RuntimeException('a float is written as text');
            }

            return ['$float' => self::float(match ($written) {
                'nan' => NAN,
                'inf' => INF,
                '-inf' => -INF,
                default => (float) $written,
            })];
        }
        $object = new stdClass();
        foreach ($fields as $name => $field) {
            $object->{$name} = self::expected($field);
        }

        return $object;
    }
}
