<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Tests;

use Lunarlight\Tools\Files;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Lunarlight\Yaml\Edit;
use Lunarlight\Yaml\Limits;
use Lunarlight\Yaml\Mapping;
use Lunarlight\Yaml\Node;
use Lunarlight\Yaml\Options;
use Lunarlight\Yaml\Sequence;
use Lunarlight\Yaml\Yaml;
use Lunarlight\Yaml\YamlError;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;
use stdClass;

/**
 * Each vector of `vectors/yaml/`, answered as the Rust crate's `tests/vectors.rs` describes them:
 * the first directory of its case says whether its text is read as one document, `read/`, or as a
 * stream, `stream/` and `suite/`, `where/` says where the text is refused, `node/` where the value
 * at a path is written and how, and `edit/set/` and `edit/put/` write a value at a path. Each float it
 * expects is written as this runner writes the double it reads as, so that two spellings of one
 * double are one answer.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'yaml';

    /** The largest integer every reader of JSON reads exactly. */
    private const int SAFE = 2 ** 53 - 1;

    /** The kind of case of the vector being answered. */
    private string $kind = '';

    /** For an edit, whether it sets or puts. */
    private string $how = '';

    #[DataProvider('vectors')]
    #[Override]
    public function testTheVectorIsAnswered(string $path): void
    {
        $case = substr($path, \strlen(Files::repository('vectors/yaml/')));
        [$this->kind, $this->how] = [...explode('/', $case), ''];
        $vector = Vector::read($path);

        self::assertSame(Vector::json(self::expected($vector->expect)), Vector::json($this->answer($vector->input)));
        self::assertSame([], $vector->input->unread(), 'the runner does not know how to read all of it');
    }

    #[Override]
    protected function answer(Input $input): array
    {
        $options = new Options();
        if ($input->has('limits')) {
            $bounds = $input->object('limits');
            $limits = new Limits();
            if ($bounds->has('bytes')) {
                $limits = $limits->bytes($bounds->number('bytes'));
            }
            if ($bounds->has('depth')) {
                $limits = $limits->depth($bounds->number('depth'));
            }
            $options = $options->limits($limits);
            if ($bounds->has('values')) {
                $options = $options->values($bounds->number('values'));
            }
        }
        $options = $options->tags($input->any('tags') === true);
        $text = $input->text('text');
        try {
            return ['ok' => match ($this->kind) {
                'read' => self::value(Yaml::read($text, $options)->root()),
                'stream', 'suite' => array_map(
                    static fn($document): mixed => self::value($document->root()),
                    Yaml::readAll($text, $options),
                ),
                'where' => self::where($text, $options),
                'node' => self::node(Yaml::read($text, $options)->root(), $input->texts('path'), $text),
                'edit' => $this->edited($input, $text, $options),
                default => throw new RuntimeException("no kind of case {$this->kind}"),
            }];
        } catch (YamlError $error) {
            return ['error' => $error->kind];
        }
    }

    /**
     * The text with the value of `input` written at its path, by {@see Edit::set()} under
     * `edit/set/` or {@see Edit::put()} under `edit/put/`.
     */
    private function edited(Input $input, string $text, Options $options): string
    {
        $value = $input->any('value');
        if ($value instanceof stdClass) {
            $value = filter_var(((array) $value)['$integer'] ?? null, FILTER_VALIDATE_INT);
        }
        if (!\is_null($value) && !\is_bool($value) && !\is_int($value) && !\is_string($value)) {
            throw new RuntimeException('a value is a scalar');
        }
        $path = $input->texts('path');

        return match ($this->how) {
            'put' => Edit::put($text, $path, $value, $options),
            'set' => Edit::set($text, $path, $value, $options),
            default => throw new RuntimeException("edit/{$this->how} is no kind of edit this runner knows"),
        };
    }

    /**
     * Where the value at `path` from `root` is written, and how.
     *
     * @param list<string> $path
     *
     * @return array<string, mixed>
     */
    private static function node(Node $root, array $path, string $text): array
    {
        $node = $root;
        foreach ($path as $step) {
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
            return ['error' => $error->kind, 'at' => $error->at, 'line' => $error->textLine];
        }
    }

    /**
     * The value of `node`, as a vector writes one: an integer past what JSON reads exactly as
     * `{"$integer": …}`, a float as `{"$float": …}`, and a mapping as an object.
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
