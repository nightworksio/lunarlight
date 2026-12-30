// A component written as content lines, each folded, each ended with `\r\n`.
//
// Nothing that is written can end a line early: a name is held to letters, digits and `-`, a
// parameter's value is written as RFC 6868 writes it and quoted where it must be, and a value with
// a control character but the tab is refused. A text is escaped when its property is made, so none
// of its own reaches here.

import { append } from '@nightworksio/lunarlight-shared';

import { IcalError } from './error.ts';
import { isName } from './read.ts';
import { controlled, fold, paramWritten } from './text.ts';
import type { Component, Property } from './tree.ts';

/**
 * The most values a written `FREEBUSY`, or a zone's `RDATE`, holds; a longer list is written as
 * several properties of the same name, which a reader joins. Fifty of the longest value either list
 * holds, a `FREEBUSY` period of two moments in UTC, 33 bytes and a comma, make a line of under 2 KiB
 * with its name and parameter, far inside the 256 KiB a reader reads by default and inside the few
 * KiB a stricter one may set; and the most bytes read of a file, 16 MiB, then hold some ten
 * thousand such properties, far inside the 200,000 a reader reads.
 */
export const MOST_VALUES_OF_A_PROPERTY = 50;

/**
 * `values` as the values of properties of one name: joined by commas, at most
 * {@link MOST_VALUES_OF_A_PROPERTY} to a property, in order, and none where there are none.
 */
export function listed(values: readonly string[]): string[] {
    const lists: string[] = [];
    for (let first = 0; first < values.length; first += MOST_VALUES_OF_A_PROPERTY) {
        lists.push(values.slice(first, first + MOST_VALUES_OF_A_PROPERTY).join(','));
    }
    return lists;
}

/** `name`, where it is letters, digits and `-`. */
function checked(name: string): string {
    if (!isName(name)) {
        throw new IcalError('name');
    }
    return name;
}

/** The content line that writes `property`, before it is folded. */
function line(property: Property): string {
    let text = checked(property.name());
    for (const param of property.params()) {
        text += `;${checked(param.name())}=${param.values().map(paramWritten).join(',')}`;
    }
    if (controlled(property.value())) {
        throw new IcalError('control');
    }
    return `${text}:${property.value()}`;
}

/**
 * `component` and every component it holds, as content lines. They are written from a list of what
 * is left to write rather than by calling itself for each it holds, so a component nested however
 * deep, which a caller may build, is written in a bounded stack.
 *
 * @throws {IcalError} `name` or `control`
 */
export function written(component: Component): string {
    let out = '';
    const steps: (Component | string)[] = [component];
    for (let step = steps.pop(); step !== undefined; step = steps.pop()) {
        if (typeof step === 'string') {
            out += fold(`END:${step}`) + '\r\n';
            continue;
        }
        const name = checked(step.name());
        out += fold(`BEGIN:${name}`) + '\r\n';
        for (const property of step.properties()) {
            out += fold(line(property)) + '\r\n';
        }
        steps.push(name);
        append(steps, [...step.components()].reverse());
    }
    return out;
}
