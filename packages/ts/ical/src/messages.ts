// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * A calendar file holds a calendar and its events, a property on each line.
 *
 * `ical.kind.too_large`
 */
export function kindTooLarge(): said.Message {
    return new said.Message('ical.kind.too_large', 'the file is larger than is read');
}

/**
 * A calendar file holds a calendar and its events, a property on each line.
 *
 * `ical.kind.line_too_long`
 */
export function kindLineTooLong(): said.Message {
    return new said.Message('ical.kind.line_too_long', 'a line is longer than is read');
}

/**
 * A component is a part of a calendar file, such as an event, and holds properties.
 *
 * `ical.kind.too_many_components`
 */
export function kindTooManyComponents(): said.Message {
    return new said.Message('ical.kind.too_many_components', 'the file has more components than are read');
}

/**
 * A component is a part of a calendar file, such as an event, and holds properties.
 *
 * `ical.kind.too_many_properties`
 */
export function kindTooManyProperties(): said.Message {
    return new said.Message('ical.kind.too_many_properties', 'the file has more properties than are read');
}

/**
 * A parameter says more of a property, such as the time zone of a time.
 *
 * `ical.kind.too_many_params`
 */
export function kindTooManyParams(): said.Message {
    return new said.Message('ical.kind.too_many_params', 'the file has more parameter values than are read');
}

/**
 * A component is a part of a calendar file, such as an event, and holds properties.
 *
 * `ical.kind.too_deep`
 */
export function kindTooDeep(): said.Message {
    return new said.Message('ical.kind.too_deep', 'components nest deeper than is read');
}

/**
 * A calendar file holds a calendar and its events, a property on each line. UTF-8 is the name of an encoding.
 *
 * `ical.kind.not_text`
 */
export function kindNotText(): said.Message {
    return new said.Message('ical.kind.not_text', 'a line is not UTF-8');
}

/**
 * A calendar file holds a calendar and its events, a property on each line. The standard calls such a line a content line.
 *
 * `ical.kind.syntax`
 */
export function kindSyntax(): said.Message {
    return new said.Message('ical.kind.syntax', 'a line is not a content line');
}

/**
 * A component is a part of a calendar file, such as an event, and holds properties.
 *
 * `ical.kind.unclosed`
 */
export function kindUnclosed(): said.Message {
    return new said.Message('ical.kind.unclosed', 'a component is not ended');
}

/**
 * A component is a part of a calendar file, such as an event, and holds properties. END is the word the file ends one with.
 *
 * `ical.kind.mismatched`
 */
export function kindMismatched(): said.Message {
    return new said.Message('ical.kind.mismatched', 'an END ends no component begun');
}

/**
 * A component is a part of a calendar file, such as an event, and holds properties.
 *
 * `ical.kind.outside`
 */
export function kindOutside(): said.Message {
    return new said.Message('ical.kind.outside', 'a property is outside every component');
}

/**
 * A calendar file holds a calendar and its events, a property on each line.
 *
 * `ical.kind.empty`
 */
export function kindEmpty(): said.Message {
    return new said.Message('ical.kind.empty', 'the file holds no calendar');
}

/**
 * A component is a part of a calendar file, such as an event, and holds properties. VCALENDAR is the word the file names a calendar by.
 *
 * `ical.kind.not_calendar`
 */
export function kindNotCalendar(): said.Message {
    return new said.Message('ical.kind.not_calendar', 'a component outside every other is not a VCALENDAR');
}

/**
 * A calendar file holds a calendar and its events, a property on each line.
 *
 * `ical.kind.several`
 */
export function kindSeveral(): said.Message {
    return new said.Message('ical.kind.several', 'the file holds more than one calendar');
}

/**
 * A value is what a property holds, such as a date.
 *
 * `ical.kind.value`
 */
export function kindValue(): said.Message {
    return new said.Message('ical.kind.value', 'a value cannot be read or written as its type');
}

/**
 * It is said of an event in a calendar.
 *
 * `ical.kind.end_and_duration`
 */
export function kindEndAndDuration(): said.Message {
    return new said.Message('ical.kind.end_and_duration', 'an event has both an end and a duration');
}

/**
 * A time zone is such as Europe/Amsterdam.
 *
 * `ical.kind.zone`
 */
export function kindZone(): said.Message {
    return new said.Message('ical.kind.zone', 'a time zone is neither defined nor known');
}

/**
 * It is said of a time in a calendar.
 *
 * `ical.kind.year`
 */
export function kindYear(): said.Message {
    return new said.Message('ical.kind.year', 'a time is outside the years 0 to 9999');
}

/**
 * It is the name of a component, a property or a parameter.
 *
 * `ical.kind.name`
 */
export function kindName(): said.Message {
    return new said.Message('ical.kind.name', 'a name is not letters, digits and -');
}

/**
 * A control character is one that is not shown.
 *
 * `ical.kind.control`
 */
export function kindControl(): said.Message {
    return new said.Message('ical.kind.control', 'a value holds a control character');
}

/**
 * What is one of the messages under `kind`. The number is the most that is read.
 *
 * `ical.part.bytes`
 */
export function partBytes(what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('ical.part.bytes', `${what.english}, which is ${most} byte`, given);
    }
    return new said.Message('ical.part.bytes', `${what.english}, which is ${most} bytes`, given);
}

/**
 * What is one of the messages under `kind`. The number is the most that is read.
 *
 * `ical.part.components`
 */
export function partComponents(what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('ical.part.components', `${what.english}, which is ${most} component`, given);
    }
    return new said.Message('ical.part.components', `${what.english}, which is ${most} components`, given);
}

/**
 * What is one of the messages under `kind`. The number is the most that is read.
 *
 * `ical.part.properties`
 */
export function partProperties(what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('ical.part.properties', `${what.english}, which is ${most} property`, given);
    }
    return new said.Message('ical.part.properties', `${what.english}, which is ${most} properties`, given);
}

/**
 * What is one of the messages under `kind`. The number is the most that is read.
 *
 * `ical.part.values`
 */
export function partValues(what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('ical.part.values', `${what.english}, which is ${most} value`, given);
    }
    return new said.Message('ical.part.values', `${what.english}, which is ${most} values`, given);
}

/**
 * What is one of the messages under `kind`. The number is the most that is read.
 *
 * `ical.part.levels`
 */
export function partLevels(what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('ical.part.levels', `${what.english}, which is ${most} level`, given);
    }
    return new said.Message('ical.part.levels', `${what.english}, which is ${most} levels`, given);
}
