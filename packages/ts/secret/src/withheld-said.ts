// What a message says, kept for another language with every credential in it withheld, as the Rust
// crate's `withheld::QuotedSaid` keeps it.

import type { Message, Said } from '@nightworksio/lunarlight-said';

import { lines, withheldText } from './withheld.ts';

/**
 * The English of a message, and what it says in no language, every credential withheld from both.
 *
 * A message is kept to be told in another language, and is written there from its arguments. So a
 * credential that is withheld from its English alone is shown to whoever reads it in Dutch, and to
 * whoever reads the arguments as JSON.
 *
 * Each text and each text of a list is withheld by itself, whoever may see it, and those of a
 * message within it. Some are a credential only beside each other, as a setting's name and its value
 * are. Where the English still reads as one with each withheld by itself, no argument is kept but a
 * name, which is a word of the application's own.
 *
 * A message with no argument is the application's own words, and stays as it is.
 */
export function withheldSaid({
    english,
    said,
}: Pick<Message, 'english' | 'said'>): Pick<Message, 'english' | 'said'> {
    if (said.given.length === 0) {
        return { english, said };
    }
    let apart = english;
    const held = said.withTexts((text) => {
        const shown = shownOf(text);
        apart = apart.replaceAll(text, () => shown);
        return shown;
    });
    const kept = shownOf(apart) === apart ? held : held.withoutValues();
    return { english: shownOf(english), said: kept };
}

/**
 * `said`, which {@link withheldSaid} answered, in the words `say` has for it, or `undefined` where it
 * has none. What the words and the arguments make together is withheld as the English is, where
 * there is an argument.
 */
export function withheldTold(
    said: Said,
    say: (said: Said) => string | undefined,
): string | undefined {
    const told = say(said);
    return told === undefined || said.given.length === 0 ? told : shownOf(told);
}

/** `text` as it is safe to show: one with no credential keeps the ends of its lines. */
function shownOf(text: string): string {
    const shown = withheldText(text);
    return shown === lines(text).join('\n') ? text : shown;
}
