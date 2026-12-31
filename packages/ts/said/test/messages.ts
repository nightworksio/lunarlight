// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** Said on the door. */
export function plainClosed(): said.Message {
    return new said.Message('acme.plain.closed', 'it\'s {closed}: "until" `eight` ${soon} \\');
}

/**
 * Two lines of note.
 * The second.
 */
export function plainLiteral(): said.Message {
    return new said.Message('acme.plain.literal', 'a literal stands');
}

/** An argument of each kind that is a text or some of them. */
export function valueWords(text: string, quoted: string, list: readonly string[], name: string, because: said.Message): said.Message {
    return new said.Message('acme.value.words', `${text}, ${said.quoted(quoted)}, ${said.listed(list)}, ${name} and ${because.english}`, [
        said.publicly('text', said.text(text)),
        said.privately('quoted', said.text(quoted)),
        said.publicly('list', said.list(list)),
        said.publicly('name', said.name(name)),
        said.privately('because', said.nested(because.said)),
    ]);
}

/** An argument of each kind that is a number or a time. */
export function valueNumbers(whole: number | bigint, digits: number | bigint, decimal: said.Decimal, instant: said.Instant, lasting: number, bytes: number): said.Message {
    return new said.Message('acme.value.numbers', `${said.grouped(whole)}, ${digits}, ${decimal.value}, ${instant.value}, ${said.lasted(lasting)} and ${said.sized(bytes)}`, [
        said.publicly('whole', said.whole(whole)),
        said.publicly('digits', said.whole(digits)),
        said.publicly('decimal', decimal),
        said.publicly('instant', instant),
        said.publicly('lasting', said.lasting(lasting)),
        said.publicly('bytes', said.bytes(bytes)),
    ]);
}

/** Words that hold what a template and a format string open with, and an argument Rust keeps the name of. */
export function valueBraces(type: string, english: string): said.Message {
    return new said.Message('acme.value.braces', `{${type}} \`\${${english}}\` \\ "it's"`, [
        said.publicly('type', said.text(type)),
        said.publicly('english', said.text(english)),
    ]);
}

/** A text alone. */
export function valueAlone(said_: string): said.Message {
    return new said.Message('acme.value.alone', said_, [
        said.publicly('said', said.text(said_)),
    ]);
}

/** A number alone. */
export function valueDigits(count: number | bigint): said.Message {
    return new said.Message('acme.value.digits', String(count), [
        said.publicly('count', said.whole(count)),
    ]);
}

/** A message alone. */
export function valueBecause(because: said.Message): said.Message {
    return new said.Message('acme.value.because', because.english, [
        said.publicly('because', said.nested(because.said)),
    ]);
}

/** Words of the application's own, said within a sentence. */
export function valuePhrase(what: string): said.Message {
    return new said.Message('acme.value.phrase', `the bot will ${what}`, [
        said.publicly('what', said.phrase(what)),
    ]);
}

/** Words written apart that open a value of a template where they meet, and a number declared to have no comma. */
export function valueJoined(count: number | bigint): said.Message {
    return new said.Message('acme.value.joined', `costs \${${count}}`, [
        said.publicly('count', said.whole(count)),
    ]);
}

/** By a number: itself, its plural, and anything else. */
export function choiceFiles(count: number | bigint): said.Message {
    const given = [
        said.publicly('count', said.whole(count)),
    ];
    if (String(count) === '0') {
        return new said.Message('acme.choice.files', 'no files', given);
    }
    if (said.one(count)) {
        return new said.Message('acme.choice.files', `${said.grouped(count)} file`, given);
    }
    if (said.many(count)) {
        return new said.Message('acme.choice.files', `${said.grouped(count)} files`, given);
    }
    return new said.Message('acme.choice.files', 'never', given);
}

/** By a name and then a number. */
export function choiceSent(vendor: string, count: number | bigint): said.Message {
    const given = [
        said.publicly('vendor', said.name(vendor)),
        said.publicly('count', said.whole(count)),
    ];
    if (vendor === 'stripe' && said.one(count)) {
        return new said.Message('acme.choice.sent', 'Stripe sent it', given);
    }
    if (vendor === 'stripe') {
        return new said.Message('acme.choice.sent', `Stripe sent ${count}`, given);
    }
    if (said.one(count)) {
        return new said.Message('acme.choice.sent', `${vendor} sent it`, given);
    }
    return new said.Message('acme.choice.sent', `${vendor} sent ${said.grouped(count)}`, given);
}

/** By a text. */
export function choiceText(given_: string): said.Message {
    const given = [
        said.privately('given', said.text(given_)),
    ];
    if (given_ === '') {
        return new said.Message('acme.choice.text', 'nothing', given);
    }
    return new said.Message('acme.choice.text', given_, given);
}

/** Behind one feature. */
export function behindFirst(): said.Message {
    return new said.Message('acme.behind.first', 'behind one');
}

/** Behind two. */
export function behindBothSecond(): said.Message {
    return new said.Message('acme.behind.both.second', 'behind both');
}

/** A sentence a stranger reads. */
export function toldClosed(): said.Sentence {
    return new said.Sentence('acme.told.closed', 'The shop is closed.');
}

/** Another sentence within one. */
export function toldBecause(name: string, because: said.Sentence): said.Sentence {
    return new said.Sentence('acme.told.because', `${name} was not sent: ${because.english}`, [
        said.publicly('name', said.text(name)),
        said.publicly('because', said.nested(because.said)),
    ]);
}

/** Another sentence alone. */
export function toldAgain(because: said.Sentence): said.Sentence {
    return new said.Sentence('acme.told.again', because.english, [
        said.publicly('because', said.nested(because.said)),
    ]);
}
