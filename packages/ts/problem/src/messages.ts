// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * The name is of an extension member of a problem document, and `_` is the character itself.
 *
 * `problem.member.name`
 */
export function memberName(): said.Message {
    return new said.Message('problem.member.name', 'the name of an extension member is not a letter and then letters, digits and `_`');
}

/**
 * The document is a problem document, which has members of its own, such as its title.
 *
 * `problem.member.reserved`
 */
export function memberReserved(): said.Message {
    return new said.Message('problem.member.reserved', 'the name of an extension member is one the document writes itself');
}

/**
 * Two extension members of one problem have the same name.
 *
 * `problem.member.repeated`
 */
export function memberRepeated(): said.Message {
    return new said.Message('problem.member.repeated', 'the problem has an extension member of the name already');
}

/**
 * A problem holds a set number of extension members at most.
 *
 * `problem.member.too_many`
 */
export function memberTooMany(): said.Message {
    return new said.Message('problem.member.too_many', 'the problem has as many extension members as it holds');
}

/**
 * The value is the text of the member, which has a most number of bytes.
 *
 * `problem.member.too_long`
 */
export function memberTooLong(): said.Message {
    return new said.Message('problem.member.too_long', 'the value of an extension member is longer than one holds');
}

/**
 * The value is JSON with lists and objects within each other.
 *
 * `problem.member.too_deep`
 */
export function memberTooDeep(): said.Message {
    return new said.Message('problem.member.too_deep', 'the value of an extension member nests deeper than one holds');
}

/**
 * JSON is the name of a format and stays as it is.
 *
 * `problem.member.json`
 */
export function memberJson(): said.Message {
    return new said.Message('problem.member.json', 'the value of an extension member is not one JSON value');
}

/**
 * Beside a problem that is shown once and came several times. It is never said for one time.
 *
 * `problem.folded.times`
 */
export function foldedTimes(times: number | bigint): said.Message {
    const given = [
        said.publicly('times', said.whole(times)),
    ];
    if (said.one(times)) {
        return new said.Message('problem.folded.times', `this happened ${times} time`, given);
    }
    return new said.Message('problem.folded.times', `this happened ${times} times`, given);
}

/**
 * How a failure reads that was still there after it was tried again, the first attempt counted. There are at least two.
 *
 * `problem.tried.still_failing`
 */
export function triedStillFailing(attempts: number | bigint): said.Message {
    return new said.Message('problem.tried.still_failing', `still failing after ${attempts} attempts`, [
        said.publicly('attempts', said.whole(attempts)),
    ]);
}
