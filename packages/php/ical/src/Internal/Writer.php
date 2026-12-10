<?php

declare(strict_types=1);

namespace Lunarlight\Ical\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\PcreFailed;
use Lunarlight\Ical\Component;
use Lunarlight\Ical\IcalError;
use Lunarlight\Ical\Property;
use Lunarlight\Ical\Reason;
use Lunarlight\Ical\Text;

/**
 * A component written as content lines, each folded, each ended with `\r\n`.
 *
 * Nothing that is written can end a line early: a name is held to letters, digits and `-`, a
 * parameter's value is written as RFC 6868 writes it and quoted where it must be, and a value with
 * a control character but the tab is refused. A text is escaped when its property is made, so none
 * of its own reaches here.
 *
 * @internal
 */
final class Writer
{
    /**
     * `component` and every component it holds, as content lines. They are written from a list of
     * what is left to write rather than by calling itself for each it holds, so a component nested
     * however deep, which a caller may build, is written in a bounded stack.
     *
     * @throws IcalError {@see Reason::Name} or {@see Reason::Control}
     * @throws PcreFailed
     */
    public static function written(Component $component): string
    {
        $out = '';
        /** @var list<Component|string> $steps */
        $steps = [$component];
        while ($steps !== []) {
            $step = array_pop($steps);
            if (\is_string($step)) {
                $out .= Text::fold("END:{$step}") . "\r\n";
                continue;
            }
            $name = self::checked($step->name());
            $out .= Text::fold("BEGIN:{$name}") . "\r\n";
            foreach ($step->properties() as $property) {
                $out .= Text::fold(self::line($property)) . "\r\n";
            }
            $steps[] = $name;
            foreach (array_reverse($step->components()) as $inner) {
                $steps[] = $inner;
            }
        }

        return $out;
    }

    /**
     * `name`, where it is letters, digits and `-`.
     *
     * @throws IcalError {@see Reason::Name}
     */
    private static function checked(string $name): string
    {
        return preg_match(Reader::NAME, $name) === 1 ? $name : throw new IcalError(Reason::Name);
    }

    /**
     * The content line that writes `property`, before it is folded.
     *
     * @throws IcalError {@see Reason::Name} or {@see Reason::Control}
     * @throws PcreFailed
     */
    private static function line(Property $property): string
    {
        $text = self::checked($property->name());
        foreach ($property->params() as $param) {
            $text .= ';' . self::checked($param->name()) . '='
                . implode(',', Lists::map(Escape::paramWritten(...), $param->values()));
        }
        if (preg_match(Reader::CONTROL, $property->value()) === 1) {
            throw new IcalError(Reason::Control);
        }

        return "{$text}:{$property->value()}";
    }
}
