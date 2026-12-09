<?php

declare(strict_types=1);

namespace Lunarlight\Yaml;

/** Why a text is not read, by the name it has in every language. */
enum Reason: string
{
    /** The text is not YAML. */
    case Syntax = 'syntax';
    /** The text holds no document. */
    case Empty = 'empty';
    /** The text holds more than one document, where one is read. */
    case Documents = 'documents';
    /** A value is written with a tag. */
    case Tag = 'tag';
    /** A mapping has a merge key, `<<`. */
    case MergeKey = 'merge_key';
    /** A key is not a scalar. */
    case Key = 'key';
    /** A mapping has a key twice. */
    case DuplicateKey = 'duplicate_key';
    /** An alias names the value it is inside. */
    case Alias = 'alias';
    /** An integer is larger than 64 bits hold. */
    case Overflow = 'overflow';
    /** The text is longer than its limit. */
    case TooLarge = 'too_large';
    /** The text nests deeper than its limit once its aliases are expanded. */
    case TooDeep = 'too_deep';
    /** The text holds more values than its limit once its aliases are expanded. */
    case TooMany = 'too_many';
    /** The values say more bytes than the limit once the aliases are expanded. */
    case TooLong = 'too_long';
    /** A path to edit names a key or an index the text does not have. */
    case NoPath = 'no_path';
    /** A path to edit steps into a scalar, or names an item by what is no index. */
    case Mismatch = 'mismatch';
    /** A path to edit names a sequence or a mapping, where only a scalar is written over. */
    case NotScalar = 'not_scalar';
    /** A path to edit reaches its value through an alias or an anchor. */
    case Shared = 'shared';
    /** A key would be added to a flow mapping. */
    case Flow = 'flow';

    /** What it means, as the end of a sentence, with the limit it went past where it has one. */
    public function says(?int $limit): string
    {
        return match ($this) {
            self::Syntax => 'the text is not YAML',
            self::Empty => 'the text holds no document',
            self::Documents => 'the text holds more than one document',
            self::Tag => 'a value is written with a tag',
            self::MergeKey => 'a mapping has a merge key',
            self::Key => 'a key is not a scalar',
            self::DuplicateKey => 'a mapping has a key twice',
            self::Alias => 'an alias names the value it is inside',
            self::Overflow => 'an integer is larger than 64 bits hold',
            self::TooLarge => "the text is longer than {$limit} bytes",
            self::TooDeep => "the text nests deeper than {$limit} once its aliases are expanded",
            self::TooMany => "the text holds more than {$limit} values once its aliases are expanded",
            self::TooLong => "the values say more than {$limit} bytes once the aliases are expanded",
            self::NoPath => 'the path names no value',
            self::Mismatch => 'the path steps into a value of another kind',
            self::NotScalar => 'the path names a sequence or a mapping',
            self::Shared => 'the path reaches its value through an alias or an anchor',
            self::Flow => 'a key would be added to a flow mapping',
        };
    }
}
