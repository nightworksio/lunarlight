// Why a frame was not read, a plan not made, or a page not shot, by the same names as in Rust.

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
export const SAYS: Readonly<Record<Reason, string>> = {
    unreadable: 'the frame is not JSON',
    too_large: 'the frame is longer than the run reads',
    too_deep: 'the frame nests deeper than the run reads',
    repeated: 'the frame names a member twice',
    malformed: 'the frame is not written as the protocol writes one',
    no_pages: 'the plan names no page',
    too_many_pages: 'the plan names more pages than a run takes',
    bad_url: "the page's address is no http or https URL a run takes",
    bad_marker: 'the marker is no attribute name a run takes',
    bad_viewport: 'the viewport has a side a run does not take',
    bad_scale: 'the device scale is outside what a run takes',
    timed_out: 'the page was not shot within its time',
    navigation: 'the browser could not go to the page',
    crashed: "the page's tab crashed or was closed",
    refused: 'the browser answered a command with an error',
    bad_measure: 'the page did not answer the measuring script as it writes',
    bad_name: "a marked element's name is not one a run takes",
    duplicate_name: 'two marked elements have the same name',
    too_many: 'the page marks more elements or texts than a run shoots',
    bad_rect: 'a rectangle is further out than any page reaches',
    bad_image: "the browser's capture is not a PNG in base64",
    closed: 'the connection to the browser ended',
    bad_selector: "a step's selector is not one a run takes",
    bad_steps: 'the steps do not begin by going somewhere and end by waiting',
    misdirected: 'a step fills in a value on a host it is not bound to',
    bad_margin: 'the margin around a text is wider than a run takes',
    elsewhere: 'the page is not of the origin a value was to be filled in at',
    unfit: 'the page has nothing the step can be done to',
    not_prepared: 'a step before the pages was not carried out',
};

/** Every reason, in the order Rust lists them. */
export const REASONS: readonly Reason[] = Object.keys(SAYS) as Reason[];

/**
 * Why a frame was not read or a plan was not made.
 *
 * It holds a reason and a number, and never a frame or an address, so any of it may be printed.
 */
export class BrowserError extends Error {
    override readonly name = 'BrowserError';
    /** Why, by the name it has in every language. */
    readonly kind: Reason;
    /**
     * The byte of the frame where it is wrong, where a frame was read; or the number of the page
     * whose address was refused, from 0, for `bad_url`.
     */
    readonly offset: number | undefined;

    constructor(kind: Reason, offset?: number) {
        const place = kind === 'bad_url' ? 'page' : 'byte';
        super(offset === undefined ? SAYS[kind] : `${SAYS[kind]}, at ${place} ${offset}`);
        this.kind = kind;
        this.offset = offset;
    }
}
