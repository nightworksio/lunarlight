// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** What is a message of its own, such as that a key was refused, and the reason another, which says why. */
export function joinedBecause(what: said.Message, reason: said.Message): said.Message {
    return new said.Message('said.joined.because', `${what.english}: ${reason.english}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('reason', said.nested(reason.said)),
    ]);
}

/** What is a message of its own, such as that a key was refused, and the reason another, which says why. The reason may name what the reader is not shown. */
export function joinedBecauseWithheld(what: said.Message, reason: said.Message): said.Message {
    return new said.Message('said.joined.because_withheld', `${what.english}: ${reason.english}`, [
        said.publicly('what', said.nested(what.said)),
        said.privately('reason', said.nested(reason.said)),
    ]);
}

/** What is a message of its own, such as that a document was not fetched. The reason is the words of another program, such as an HTTP client, in English. */
export function joinedBecauseWords(what: said.Message, reason: string): said.Message {
    return new said.Message('said.joined.because_words', `${what.english}: ${reason}`, [
        said.publicly('what', said.nested(what.said)),
        said.privately('reason', said.text(reason)),
    ]);
}

/** What is a message of its own, which says what is wrong, and the byte where in what was read it is, counted from 0. */
export function joinedAtByte(what: said.Message, at: number | bigint): said.Message {
    return new said.Message('said.joined.at_byte', `${what.english}, at byte ${at}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('at', said.whole(at)),
    ]);
}

/** What is a message of its own, which says what is wrong. The line and the column are where in a file it is, each counted from 1; the column is the place of the character on its line. */
export function joinedAtLine(line: number | bigint, column: number | bigint, what: said.Message): said.Message {
    return new said.Message('said.joined.at_line', `line ${line}, column ${column}: ${what.english}`, [
        said.publicly('line', said.whole(line)),
        said.publicly('column', said.whole(column)),
        said.publicly('what', said.nested(what.said)),
    ]);
}

/** The file is one a program was handed to read, such as one of settings. */
export function refusedFileTooLong(limit: number | bigint): said.Sentence {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Sentence('said.refused.file_too_long', `the file is longer than ${limit} byte`, given);
    }
    return new said.Sentence('said.refused.file_too_long', `the file is longer than ${limit} bytes`, given);
}

/** The text is one a program was handed to read, such as a feed or a document. */
export function refusedTextTooLong(limit: number | bigint): said.Sentence {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Sentence('said.refused.text_too_long', `the text is longer than ${limit} byte`, given);
    }
    return new said.Sentence('said.refused.text_too_long', `the text is longer than ${limit} bytes`, given);
}

/** The file is one a program was handed to read, such as a table or a calendar, and the program holds it to a size. */
export function refusedFileTooLarge(): said.Sentence {
    return new said.Sentence('said.refused.file_too_large', 'the file is larger than is read');
}

/** The text is one a program was handed to read, whose parts stand within each other, such as the lists and objects of JSON. */
export function refusedTooDeep(limit: number | bigint): said.Sentence {
    return new said.Sentence('said.refused.too_deep', `the text nests deeper than ${limit}`, [
        said.publicly('limit', said.whole(limit)),
    ]);
}

/** The text is one a program was handed to read. UTF-8 is the name of an encoding of text and stays as it is. */
export function refusedNotUtf8(): said.Sentence {
    return new said.Sentence('said.refused.not_utf8', 'the text is not UTF-8');
}

/** Something was to be made of random bytes, so that nobody can guess it. */
export function refusedUnrandom(): said.Sentence {
    return new said.Sentence('said.refused.unrandom', 'no random bytes could be drawn');
}

/** The host is the machine or the platform the program runs on. */
export function refusedHostUnrandom(): said.Sentence {
    return new said.Sentence('said.refused.host_unrandom', 'the host gave no random bytes');
}

/** Something was to be made of random bytes. The reason is a message of its own, which says why the source of the random bytes gave none. */
export function unrandomBecause(reason: said.Message): said.Message {
    return new said.Message('said.unrandom.because', `no random bytes could be drawn: ${reason.english}`, [
        said.privately('reason', said.nested(reason.said)),
    ]);
}

/** Something was to be made of random bytes. The reason is what the source of the random bytes threw, in English. */
export function unrandomThrown(reason: string): said.Message {
    return new said.Message('said.unrandom.thrown', `no random bytes could be drawn: ${reason}`, [
        said.privately('reason', said.text(reason)),
    ]);
}

/** Something was to be made of random bytes, so that nobody can guess it. */
export function explainedUnrandom(): said.Sentence {
    return new said.Sentence('said.explained.unrandom', 'No random bytes could be drawn.');
}
