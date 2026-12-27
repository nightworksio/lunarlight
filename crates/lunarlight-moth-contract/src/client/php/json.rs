//! `Json.php` of a PHP client, after its namespace: the reader and the
//! writer of the types' JSON, by their constructors.

/// `Json.php`'s class, after its doc and up to its list of types.
pub(super) const JSON_OPENING: &str = r"final class Json
{
    /** Every class, enum and interface of the types, among which an interface's classes are found. */
    private const TYPES = [";

/// `Json.php`'s class, after its list of types.
pub(super) const JSON_BODY: &str = r#"    ];

    /**
     * The value `json` reads as, of `type`, a class or an interface or a
     * union of them as phpstan writes one, or null where it is none.
     */
    public static function read(string $type, #[\SensitiveParameter] string $json): ?object
    {
        $at = 0;
        try {
            $value = json_decode($json, false, 512, \JSON_THROW_ON_ERROR);
        } catch (\JsonException) {
            return null;
        }
        [$fits, $read] = self::value(self::union($type, $at, ''), $value);
        return $fits && is_object($read) ? $read : null;
    }

    /**
     * `value`, of `type`, a class or an interface or a union of them, as
     * JSON.
     *
     * @throws \JsonException
     */
    public static function write(string $type, #[\SensitiveParameter] object $value): string
    {
        $at = 0;
        $flags = \JSON_THROW_ON_ERROR | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_PRESERVE_ZERO_FRACTION;
        return json_encode(self::out(self::union($type, $at, ''), $value), $flags);
    }

    /**
     * The list `json` reads as, each item of `type` as `read` reads one, or
     * null where it is no list of them.
     *
     * @return list<object>|null
     */
    public static function readList(string $type, #[\SensitiveParameter] string $json): ?array
    {
        $at = 0;
        try {
            $value = json_decode($json, false, 512, \JSON_THROW_ON_ERROR);
        } catch (\JsonException) {
            return null;
        }
        [$fits, $read] = self::value(['list', self::union($type, $at, '')], $value);
        return $fits ? $read : null;
    }

    /**
     * `values`, a list each of `type`, as `write` writes one, as JSON.
     *
     * @param array<mixed> $values
     * @throws \JsonException
     * @throws \TypeError where it is no list, or holds what is not of `type`.
     */
    public static function writeList(string $type, #[\SensitiveParameter] array $values): string
    {
        $at = 0;
        $item = self::union($type, $at, '');
        if (!array_is_list($values) || !array_all($values, fn (mixed $value): bool => self::holds($item, $value))) {
            throw new \TypeError('the body is not a list of its type');
        }
        $flags = \JSON_THROW_ON_ERROR | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_PRESERVE_ZERO_FRACTION;
        return json_encode(self::out(['list', $item], $values), $flags);
    }

    /**
     * The query of each value of `pairs` that is given, each a pair of its own.
     *
     * @param list<array{string, string|list<string>|null}> $pairs
     */
    public static function query(#[\SensitiveParameter] array $pairs): string
    {
        $given = [];
        foreach ($pairs as [$name, $value]) {
            foreach ((array) $value as $each) {
                $given[] = rawurlencode($name) . '=' . rawurlencode($each);
            }
        }
        return $given === [] ? '' : '?' . implode('&', $given);
    }

    /**
     * Whether an answer of `headers` is a problem, as RFC 9457 writes one, by
     * its content type: an error, though its status is one the operation
     * answers on.
     *
     * @param array<string, string> $headers
     */
    public static function problem(#[\SensitiveParameter] array $headers): bool
    {
        $type = array_change_key_case($headers)['content-type'] ?? '';
        return str_starts_with(strtolower(ltrim($type)), 'application/problem+json');
    }

    /**
     * Whether `value` is of `type`, and what it reads as.
     *
     * @param array{string, mixed} $type
     * @return array{bool, mixed}
     */
    private static function value(array $type, #[\SensitiveParameter] mixed $value): array
    {
        [$kind, $of] = $type;
        switch ($kind) {
            case 'union':
                foreach ($of as $part) {
                    $read = self::value($part, $value);
                    if ($read[0]) {
                        return $read;
                    }
                }
                return [false, null];
            case 'literal':
                return [$value === $of, $value];
            case 'list':
            case 'tuple':
                if (!is_array($value) || ($kind === 'tuple' && count($value) !== count($of))) {
                    return [false, null];
                }
                $items = [];
                foreach ($value as $index => $item) {
                    [$fits, $read] = self::value($kind === 'list' ? $of : $of[$index], $item);
                    if (!$fits) {
                        return [false, null];
                    }
                    $items[] = $read;
                }
                return [true, $items];
            case 'map':
                if (!$value instanceof \stdClass) {
                    return [false, null];
                }
                $members = [];
                foreach (get_object_vars($value) as $name => $member) {
                    [$fits, $read] = self::value($of, $member);
                    if (!$fits) {
                        return [false, null];
                    }
                    $members[(string) $name] = $read;
                }
                return [true, $members];
            case 'class':
                return self::instance($of, $value);
            default:
                return match ($of) {
                    'int' => [is_int($value), $value],
                    'float' => [is_int($value) || is_float($value), is_int($value) ? (float) $value : $value],
                    'string' => [is_string($value), $value],
                    'bool' => [is_bool($value), $value],
                    'true' => [$value === true, $value],
                    'false' => [$value === false, $value],
                    'null' => [$value === null, null],
                    'array' => [is_array($value) || $value instanceof \stdClass, self::plain($value)],
                    default => [true, self::plain($value)],
                };
        }
    }

    /**
     * Whether `value` is of the class, enum or interface `class`, and what
     * it reads as: a class by its constructor, an enum by its value, and an
     * interface as the first class of it that it is.
     *
     * @return array{bool, mixed}
     */
    private static function instance(string $class, #[\SensitiveParameter] mixed $value): array
    {
        if (enum_exists($class)) {
            if (!is_subclass_of($class, \BackedEnum::class) || !is_string($value)) {
                return [false, null];
            }
            $case = $class::tryFrom($value);
            return [$case !== null, $case];
        }
        if (interface_exists($class)) {
            foreach (self::TYPES as $variant) {
                if (is_subclass_of($variant, $class)) {
                    $read = self::instance($variant, $value);
                    if ($read[0]) {
                        return $read;
                    }
                }
            }
            return [false, null];
        }
@READ@        if (!class_exists($class) || !$value instanceof \stdClass) {
            return [false, null];
        }
        $members = get_object_vars($value);
        $arguments = [];
        $named = [];
        $rest = null;
        foreach (self::parameters($class) as [$parameter, $json, $type]) {
            $default = $parameter->isDefaultValueAvailable() ? $parameter->getDefaultValue() : null;
            if ($default === []) {
                $rest = [$parameter->getName(), $type];
                continue;
            }
            $named[$json] = true;
            if (array_key_exists($json, $members)) {
                [$fits, $read] = self::value($type, $members[$json]);
                if (!$fits) {
                    return [false, null];
                }
                $arguments[$parameter->getName()] = $read;
            } elseif (!$default instanceof \UnitEnum) {
                // Only a field that may be left out defaults to `_Unset`; a
                // variant's tag defaults to its value, and is always there.
                return [false, null];
            }
        }
        if ($rest !== null) {
            [$fits, $read] = self::value($rest[1], (object) array_diff_key($members, $named));
            if (!$fits) {
                return [false, null];
            }
            $arguments[$rest[0]] = $read;
        }
        return [true, new $class(...$arguments)];
    }

@OTHER@    /**
     * `value`, of `type`, as `json_encode` writes it: an object as one of
     * its JSON's members, a field left out left out.
     *
     * @param array{string, mixed} $type
     */
    private static function out(array $type, #[\SensitiveParameter] mixed $value): mixed
    {
        [$kind, $of] = $type;
        if ($kind === 'union') {
            foreach ($of as $part) {
                if (self::holds($part, $value)) {
                    return self::out($part, $value);
                }
            }
            return $value;
        }
        if (($kind === 'list' || $kind === 'tuple') && is_array($value)) {
            $items = [];
            foreach (array_values($value) as $index => $item) {
                $items[] = self::out($kind === 'list' ? $of : ($of[$index] ?? ['scalar', 'mixed']), $item);
            }
            return $items;
        }
        if ($kind === 'map' && is_array($value)) {
            $members = new \stdClass();
            foreach ($value as $name => $member) {
                $members->{(string) $name} = self::out($of, $member);
            }
            return $members;
        }
        if ($value instanceof \BackedEnum) {
            return $value->value;
        }
        if (!is_object($value) || $value instanceof \UnitEnum || $value instanceof \stdClass) {
            return $value;
        }
@WRITTEN@        $members = new \stdClass();
        foreach (self::parameters($value::class) as [$parameter, $json, $parameterType]) {
            $member = $value->{$parameter->getName()};
            if ($member instanceof \UnitEnum && !$member instanceof \BackedEnum) {
                continue;
            }
            $default = $parameter->isDefaultValueAvailable() ? $parameter->getDefaultValue() : null;
            if ($default === [] && is_array($member)) {
                foreach ($member as $name => $kept) {
                    $members->{(string) $name} = self::out($parameterType[1], $kept);
                }
                continue;
            }
            $members->{$json} = self::out($parameterType, $member);
        }
        return $members;
    }

    /**
     * Whether `value` is of the part `type` of a union, by what it is at
     * its top.
     *
     * @param array{string, mixed} $type
     */
    private static function holds(array $type, #[\SensitiveParameter] mixed $value): bool
    {
        [$kind, $of] = $type;
        return match ($kind) {
            'union' => array_any($of, fn (array $part): bool => self::holds($part, $value)),
            'literal' => $value === $of,
            'list' => is_array($value) && array_is_list($value),
            'tuple' => is_array($value) && array_is_list($value) && count($value) === count($of),
            'map' => is_array($value),
            'class' => $value instanceof $of,
            default => match ($of) {
                'int' => is_int($value),
                'float' => is_float($value) || is_int($value),
                'string' => is_string($value),
                'bool' => is_bool($value),
                'true' => $value === true,
                'false' => $value === false,
                'null' => $value === null,
                'array' => is_array($value),
                default => true,
            },
        };
    }

    /** `value`, its objects as arrays of their members. */
    private static function plain(#[\SensitiveParameter] mixed $value): mixed
    {
        if ($value instanceof \stdClass) {
            $value = get_object_vars($value);
        }
        return is_array($value) ? array_map(self::plain(...), $value) : $value;
    }

    /**
     * Each parameter of the constructor of `class`, with its name in the
     * JSON and its type: as phpstan reads it in the constructor's doc, or
     * as PHP declares it.
     *
     * @return list<array{\ReflectionParameter, string, array{string, mixed}}>
     */
    private static function parameters(string $class): array
    {
        $reflected = new \ReflectionClass($class);
        $constructor = $reflected->getConstructor();
        if ($constructor === null) {
            return [];
        }
        $space = $reflected->getNamespaceName();
        $said = [];
        $doc = (string) $constructor->getDocComment();
        $at = 0;
        while (($found = strpos($doc, '@param', $at)) !== false) {
            $at = $found + 6;
            $type = self::union($doc, $at, $space);
            if (preg_match('/\G\s*\$(\w+)/', $doc, $name, 0, $at) === 1) {
                $said[$name[1]] = $type;
            }
        }
        $parameters = [];
        foreach ($constructor->getParameters() as $parameter) {
            $json = $parameter->getName();
            foreach ($parameter->getAttributes() as $attribute) {
                if (str_ends_with($attribute->getName(), '\_Json')) {
                    $json = (string) ($attribute->getArguments()[0] ?? $json);
                }
            }
            $declared = (string) $parameter->getType();
            $position = 0;
            $type = $said[$parameter->getName()] ?? self::union($declared, $position, '');
            $parameters[] = [$parameter, $json, $type];
        }
        return $parameters;
    }

    /**
     * The type `text` writes from `at`, as phpstan reads one, each name of
     * a class resolved in the namespace `space`.
     *
     * @return array{string, mixed}
     */
    private static function union(string $text, int &$at, string $space): array
    {
        $parts = [self::part($text, $at, $space)];
        while (self::take($text, $at, '|')) {
            $parts[] = self::part($text, $at, $space);
        }
        return count($parts) === 1 ? $parts[0] : ['union', $parts];
    }

    /**
     * One part of a union.
     *
     * @return array{string, mixed}
     */
    private static function part(string $text, int &$at, string $space): array
    {
        if (self::take($text, $at, '?')) {
            return ['union', [self::part($text, $at, $space), ['scalar', 'null']]];
        }
        foreach (["'", '"'] as $quote) {
            if (self::take($text, $at, $quote)) {
                return ['literal', self::quoted($text, $at, $quote)];
            }
        }
        if (preg_match('/\G-?\d+/', $text, $number, 0, $at) === 1) {
            $at += strlen($number[0]);
            return ['literal', (int) $number[0]];
        }
        preg_match('/\G\\\\?[A-Za-z_][A-Za-z0-9_\\\\]*/', $text, $word, 0, $at);
        $name = $word[0] ?? '';
        $at += strlen($name);
        if ($name === 'list' && self::take($text, $at, '<')) {
            $item = self::union($text, $at, $space);
            self::take($text, $at, '>');
            return ['list', $item];
        }
        if ($name === 'array' && self::take($text, $at, '<')) {
            self::union($text, $at, $space);
            self::take($text, $at, ',');
            $member = self::union($text, $at, $space);
            self::take($text, $at, '>');
            return ['map', $member];
        }
        if ($name === 'array' && self::take($text, $at, '{')) {
            $items = [self::union($text, $at, $space)];
            while (self::take($text, $at, ',')) {
                $items[] = self::union($text, $at, $space);
            }
            self::take($text, $at, '}');
            return ['tuple', $items];
        }
        if (in_array($name, ['int', 'float', 'string', 'bool', 'true', 'false', 'null', 'mixed', 'array'], true)) {
            return ['scalar', $name];
        }
        if (str_starts_with($name, '\\') || $space === '') {
            return ['class', ltrim($name, '\\')];
        }
        return ['class', $space . '\\' . $name];
    }

    /** The text of a literal in `quote`, from after its opening quote, read past its closing one. */
    private static function quoted(string $text, int &$at, string $quote): string
    {
        $read = '';
        $length = strlen($text);
        while ($at < $length && $text[$at] !== $quote) {
            $character = $text[$at];
            $next = $text[$at + 1] ?? '';
            $at++;
            if ($character !== '\\') {
                $read .= $character;
                continue;
            }
            if ($quote === "'") {
                $read .= ($next === "'" || $next === '\\') ? $next : '\\' . $next;
                $at++;
                continue;
            }
            $at++;
            if ($next === 'u' && preg_match('/\G\{([0-9a-fA-F]+)\}/', $text, $code, 0, $at) === 1) {
                $read .= mb_chr((int) hexdec($code[1]), 'UTF-8');
                $at += strlen($code[0]);
                continue;
            }
            $read .= match ($next) {
                'n' => "\n",
                'r' => "\r",
                't' => "\t",
                default => $next,
            };
        }
        $at++;
        return $read;
    }

    /** Whether `mark` is next in `text`, past any space, and moves `at` past it where it is. */
    private static function take(string $text, int &$at, string $mark): bool
    {
        while (($text[$at] ?? '') === ' ') {
            $at++;
        }
        if (substr($text, $at, strlen($mark)) !== $mark) {
            return false;
        }
        $at += strlen($mark);
        return true;
    }
}"#;

/// What the reader and the writer say of a value a union was not generated
/// with, where the types are open: each a place in [`JSON_BODY`] and its
/// text.
pub(super) const OPENED: [(&str, &str); 3] = [
    (
        "@READ@",
        r"        $known = self::known($class);
        if ($known !== null) {
            return self::other($class, $known, $value);
        }
",
    ),
    (
        "@WRITTEN@",
        r"        if (self::known($value::class) !== null) {
            return is_array($value->value) ? (object) $value->value : $value->value;
        }
",
    ),
    (
        "@OTHER@",
        r"    /**
     * What the class `class` of a value its union was not generated with is
     * told apart by, as `#[_Known]` gives it: what the union names, and the
     * tag it does under where it has one. Null for any other class.
     *
     * @return array{list<string>, ?string}|null
     */
    private static function known(string $class): ?array
    {
        $constructor = class_exists($class) ? (new \ReflectionClass($class))->getConstructor() : null;
        foreach ($constructor?->getParameters() ?? [] as $parameter) {
            foreach ($parameter->getAttributes() as $attribute) {
                if (str_ends_with($attribute->getName(), '\_Known')) {
                    $arguments = $attribute->getArguments();
                    return [$arguments[0], $arguments[1] ?? null];
                }
            }
        }
        return null;
    }

    /**
     * Whether `value` is one the union of `class` does not name, `known`
     * says, and what it reads as: itself, whole. One it does name is of a
     * variant of its own or of none.
     *
     * @param array{list<string>, ?string} $known
     * @return array{bool, mixed}
     */
    private static function other(string $class, array $known, #[\SensitiveParameter] mixed $value): array
    {
        [$names, $tag] = $known;
        $members = $value instanceof \stdClass ? get_object_vars($value) : null;
        if ($tag !== null) {
            $said = $members[$tag] ?? null;
        } else {
            $said = $members === null ? $value : (count($members) === 1 ? (string) array_key_first($members) : null);
        }
        if (!is_string($said) || in_array($said, $names, true)) {
            return [false, null];
        }
        return [true, new $class(self::plain($value))];
    }

",
    ),
];

/// `Json.php`'s doc.
pub(super) const JSON_DOC: &str = "The JSON of the types, read into them and written from them by their constructors: each parameter's type as phpstan reads it in the constructor's doc, or as PHP declares it where the doc says nothing, its name in the JSON as `#[_Json]` gives it, and a field left out as `_Unset`.\n\n@internal";
