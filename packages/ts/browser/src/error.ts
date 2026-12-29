// Why a frame was not read, a plan not made, or a page not shot, by the same names as in Rust.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** Why a frame was not read, a plan not made, or a page not shot, by its name in every language. */
export type Reason =
    | 'unreadable'
    | 'too_large'
    | 'too_deep'
    | 'repeated'
    | 'malformed'
    | 'no_pages'
    | 'too_many_pages'
    | 'bad_url'
    | 'bad_marker'
    | 'bad_viewport'
    | 'bad_scale'
    | 'timed_out'
    | 'navigation'
    | 'crashed'
    | 'refused'
    | 'bad_measure'
    | 'bad_name'
    | 'duplicate_name'
    | 'too_many'
    | 'bad_rect'
    | 'bad_image'
    | 'closed'
    | 'bad_selector'
    | 'bad_steps'
    | 'misdirected'
    | 'bad_margin'
    | 'elsewhere'
    | 'unfit'
    | 'not_prepared';

/** What each reason means, as a sentence without its full stop. */
const SAID: Readonly<Record<Reason, () => Message>> = {
    unreadable: messages.reasonUnreadable,
    too_large: messages.reasonTooLarge,
    too_deep: messages.reasonTooDeep,
    repeated: messages.reasonRepeated,
    malformed: messages.reasonMalformed,
    no_pages: messages.reasonNoPages,
    too_many_pages: messages.reasonTooManyPages,
    bad_url: messages.reasonBadUrl,
    bad_marker: messages.reasonBadMarker,
    bad_viewport: messages.reasonBadViewport,
    bad_scale: messages.reasonBadScale,
    timed_out: messages.reasonTimedOut,
    navigation: messages.reasonNavigation,
    crashed: messages.reasonCrashed,
    refused: messages.reasonRefused,
    bad_measure: messages.reasonBadMeasure,
    bad_name: messages.reasonBadName,
    duplicate_name: messages.reasonDuplicateName,
    too_many: messages.reasonTooMany,
    bad_rect: messages.reasonBadRect,
    bad_image: messages.reasonBadImage,
    closed: messages.reasonClosed,
    bad_selector: messages.reasonBadSelector,
    bad_steps: messages.reasonBadSteps,
    misdirected: messages.reasonMisdirected,
    bad_margin: messages.reasonBadMargin,
    elsewhere: messages.reasonElsewhere,
    unfit: messages.reasonUnfit,
    not_prepared: messages.reasonNotPrepared,
};

/** Every reason, in the order Rust lists them. */
export const REASONS: readonly Reason[] = Object.keys(SAID) as Reason[];

/** What `reason` means, as a sentence without its full stop. */
export function says(reason: Reason): string {
    return SAID[reason]().english;
}

/**
 * Why a frame was not read or a plan was not made.
 *
 * It holds a reason and a number, and never a frame or an address, so any of it may be printed.
 */
export class BrowserError extends Error implements Says {
    override readonly name = 'BrowserError';
    /** What it says, in no language. */
    readonly said: Said;
    /** Why, by the name it has in every language. */
    readonly kind: Reason;
    /**
     * The byte of the frame where it is wrong, where a frame was read; or the number of the page
     * whose address was refused, from 0, for `bad_url`.
     */
    readonly offset: number | undefined;

    constructor(kind: Reason, offset?: number) {
        const message = messageAt(kind, offset);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.offset = offset;
    }
}

/** What an error of `kind` says, `offset` around it where one is known: a page's, for an address. */
function messageAt(kind: Reason, offset: number | undefined): Message {
    const reason = SAID[kind]();
    if (offset === undefined) {
        return reason;
    }
    return kind === 'bad_url' ? messages.atPage(reason, offset) : messages.atByte(reason, offset);
}
