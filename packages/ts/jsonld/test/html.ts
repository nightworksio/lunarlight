// The steps the HTML tests write a page's events as, each event held on the way to follow on from
// the one before, so that every case of `html.test.ts` also shows the events cover the page.
import { lossy, utf8 } from '@nightworksio/lunarlight-bytes';
import { expect } from 'vitest';

import { type Event, HtmlReader } from '../src/html/tree.ts';
import { PageStop } from '../src/stop.ts';

/** Where an event stands in the page, where it stands anywhere. */
function span(event: Event): readonly [number, number] | undefined {
    switch (event.kind) {
        case 'start':
            return [event.tag.start, event.tag.end];
        case 'end':
        case 'text':
        case 'other':
            return [event.start, event.end];
        case 'eof':
            return undefined;
    }
}

/**
 * Every event of `html`, each starting where the one before it ended, the last ending where the
 * page does, and every element ended.
 */
export function events(html: string, depth = 128): Event[] {
    const bytes = utf8(html);
    const reader = new HtmlReader(bytes, depth);
    const found: Event[] = [];
    let at = html.startsWith('\ufeff') ? 3 : 0;
    let open = 0;
    for (;;) {
        const event = reader.next();
        found.push(event);
        const range = span(event);
        // An end implied by what follows stands where that starts, which is where the last event
        // ended.
        if (range !== undefined) {
            expect(range[0], `${html}: ${event.kind} follows on`).toBe(at);
            at = range[1];
        }
        if (event.kind === 'start') {
            open += 1;
        } else if (event.kind === 'end') {
            open -= 1;
        } else if (event.kind === 'eof') {
            expect(at, `${html}: the events reach the end`).toBe(bytes.length);
            expect(open, `${html}: every element ends`).toBe(0);
            return found;
        }
    }
}

/** Each event of `html` as the step it is. */
export function steps(html: string): string[] {
    const bytes = utf8(html);
    const said = (start: number, end: number): string => lossy(bytes.subarray(start, end));
    return events(html).map((event) => {
        switch (event.kind) {
            case 'start':
                return `<${said(event.tag.start, event.tag.end)}`;
            case 'end':
                return event.start === event.end
                    ? `>@${String(event.start)}`
                    : `>${said(event.start, event.end)}`;
            case 'text':
                return `t${said(event.start, event.end)}`;
            case 'other':
                return `-${said(event.start, event.end)}`;
            case 'eof':
                return 'eof';
        }
    });
}

/** The elements of `html` in the order they start, each as its name and its bytes. */
function outers(html: string): (readonly [string, string])[] {
    const bytes = utf8(html);
    const found: [string, string][] = [];
    const open: { readonly name: string; readonly start: number; readonly index: number }[] = [];
    for (const event of events(html)) {
        if (event.kind === 'start') {
            open.push({ name: event.tag.name, start: event.tag.start, index: found.length });
            found.push([event.tag.name, '']);
        } else if (event.kind === 'end') {
            const element = open.pop();
            if (element !== undefined) {
                found[element.index] = [
                    element.name,
                    lossy(bytes.subarray(element.start, event.end)),
                ];
            }
        }
    }
    return found;
}

/** The bytes the element named `name`, the `nth` of that name, stands in. */
export function outerOf(html: string, name: string, nth: number): string | undefined {
    return outers(html).filter(([found]) => found.toLowerCase() === name.toLowerCase())[nth]?.[1];
}

/** Where reading `html` within `depth` stops, and why. */
export function refused(html: string, depth = 128): readonly [string, number] {
    try {
        events(html, depth);
    } catch (error) {
        if (error instanceof PageStop) {
            return [error.kind, error.at];
        }
        throw error;
    }
    throw new Error(`${html} is read`);
}
