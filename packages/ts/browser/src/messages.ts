// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A frame is a message the browser sent, written as JSON. */
export function reasonUnreadable(): said.Message {
    return new said.Message('browser.reason.unreadable', 'the frame is not JSON');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A frame is a message the browser sent, written as JSON. */
export function reasonTooLarge(): said.Message {
    return new said.Message('browser.reason.too_large', 'the frame is longer than the run reads');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A frame is a message the browser sent, written as JSON. */
export function reasonTooDeep(): said.Message {
    return new said.Message('browser.reason.too_deep', 'the frame nests deeper than the run reads');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A frame is a message the browser sent, written as JSON. */
export function reasonRepeated(): said.Message {
    return new said.Message('browser.reason.repeated', 'the frame names a member twice');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A frame is a message the browser sent, written as JSON. */
export function reasonMalformed(): said.Message {
    return new said.Message('browser.reason.malformed', 'the frame is not written as the protocol writes one');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. */
export function reasonNoPages(): said.Message {
    return new said.Message('browser.reason.no_pages', 'the plan names no page');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. */
export function reasonTooManyPages(): said.Message {
    return new said.Message('browser.reason.too_many_pages', 'the plan names more pages than a run takes');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. */
export function reasonBadUrl(): said.Message {
    return new said.Message('browser.reason.bad_url', "the page's address is no http or https URL a run takes");
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Elements of a page are marked by an attribute, each with a name. The marker is that attribute. */
export function reasonBadMarker(): said.Message {
    return new said.Message('browser.reason.bad_marker', 'the marker is no attribute name a run takes');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. The viewport is the part of a page that is seen at once. */
export function reasonBadViewport(): said.Message {
    return new said.Message('browser.reason.bad_viewport', 'the viewport has a side a run does not take');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. The device scale is how many dots of a screen are drawn for one of the page. */
export function reasonBadScale(): said.Message {
    return new said.Message('browser.reason.bad_scale', 'the device scale is outside what a run takes');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. To shoot a page is to take its picture. */
export function reasonTimedOut(): said.Message {
    return new said.Message('browser.reason.timed_out', 'the page was not shot within its time');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. */
export function reasonNavigation(): said.Message {
    return new said.Message('browser.reason.navigation', 'the browser could not go to the page');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. */
export function reasonCrashed(): said.Message {
    return new said.Message('browser.reason.crashed', "the page's tab crashed or was closed");
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. */
export function reasonRefused(): said.Message {
    return new said.Message('browser.reason.refused', 'the browser answered a command with an error');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. The measuring script is code the run has the page run, to learn where its elements are. */
export function reasonBadMeasure(): said.Message {
    return new said.Message('browser.reason.bad_measure', 'the page did not answer the measuring script as it writes');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Elements of a page are marked by an attribute, each with a name. */
export function reasonBadName(): said.Message {
    return new said.Message('browser.reason.bad_name', "a marked element's name is not one a run takes");
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Elements of a page are marked by an attribute, each with a name. */
export function reasonDuplicateName(): said.Message {
    return new said.Message('browser.reason.duplicate_name', 'two marked elements have the same name');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Elements of a page are marked by an attribute, each with a name. To shoot an element is to take its picture. */
export function reasonTooMany(): said.Message {
    return new said.Message('browser.reason.too_many', 'the page marks more elements or texts than a run shoots');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. The rectangle is where an element of the page is. */
export function reasonBadRect(): said.Message {
    return new said.Message('browser.reason.bad_rect', 'a rectangle is further out than any page reaches');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. PNG is a format of pictures, and base64 a way to write one as text. */
export function reasonBadImage(): said.Message {
    return new said.Message('browser.reason.bad_image', "the browser's capture is not a PNG in base64");
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. */
export function reasonClosed(): said.Message {
    return new said.Message('browser.reason.closed', 'the connection to the browser ended');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in. A selector is the text that says which element of the page one is done to. */
export function reasonBadSelector(): said.Message {
    return new said.Message('browser.reason.bad_selector', "a step's selector is not one a run takes");
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in. */
export function reasonBadSteps(): said.Message {
    return new said.Message('browser.reason.bad_steps', 'the steps do not begin by going somewhere and end by waiting');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in. The value is one such as a password, bound to the hosts it may be sent to. */
export function reasonMisdirected(): said.Message {
    return new said.Message('browser.reason.misdirected', 'a step fills in a value on a host it is not bound to');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. The margin is what is kept around a text in its picture. */
export function reasonBadMargin(): said.Message {
    return new said.Message('browser.reason.bad_margin', 'the margin around a text is wider than a run takes');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in. The origin is the scheme, the host and the port of an address. */
export function reasonElsewhere(): said.Message {
    return new said.Message('browser.reason.elsewhere', 'the page is not of the origin a value was to be filled in at');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in. */
export function reasonUnfit(): said.Message {
    return new said.Message('browser.reason.unfit', 'the page has nothing the step can be done to');
}

/** A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in. */
export function reasonNotPrepared(): said.Message {
    return new said.Message('browser.reason.not_prepared', 'a step before the pages was not carried out');
}

/** The reason is one of the messages under `reason`. The byte is that of the text where it is wrong, counted from 0. */
export function atByte(reason: said.Message, at: number | bigint): said.Message {
    return new said.Message('browser.at.byte', `${reason.english}, at byte ${at}`, [
        said.publicly('reason', said.nested(reason.said)),
        said.publicly('at', said.whole(at)),
    ]);
}

/** The reason is `reason.bad_url`. The page is the number of one in the plan, counted from 0. */
export function atPage(reason: said.Message, at: number | bigint): said.Message {
    return new said.Message('browser.at.page', `${reason.english}, at page ${at}`, [
        said.publicly('reason', said.nested(reason.said)),
        said.publicly('at', said.whole(at)),
    ]);
}
