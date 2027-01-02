import {
    counts,
    cut,
    first,
    isWhite,
    trimmedWhite,
    wellFormed,
} from '@nightworksio/lunarlight-shared';

import { read, writtenAt } from './escaped.ts';
import { withoutJwts } from './jwt.ts';
import { holdsARun, isACommit, isLongEnough, readsAsKey, withoutRuns } from './key.ts';
import { Logins } from './logins.ts';
import { holdsACredentialWord, isAKeyName, isSecret, namesACommit, namesAKey } from './names.ts';
import { REDACTED } from './secret.ts';

import {
    hasScheme,
    hidesTheLine,
    inGiven,
    loginWithoutScheme,
    nameAndGiven,
    namesAField,
    parts,
    readsAsName,
    readsAsSetting,
} from './login.ts';

/**
 * What stands in place of a credential that was taken out: the marker of the secret package, so a
 * scan for it finds what any component took out.
 */
export { REDACTED };

/** What a segment of a path says of the next one. */
interface Announced {
    /** That it is a credential. */
    readonly credential: boolean;
    /**
     * That a strict reading takes it for one, which is kept apart: what the rules withhold without
     * that reading, they withhold with it.
     */
    readonly suspect: boolean;
    /** That forty hexadecimal digits in it are a commit's hash. */
    readonly commit: boolean;
    /** That it stands behind another that is shown, as a name behind its owner's does. */
    readonly owned: boolean;
}

const NOTHING: Announced = { credential: false, suspect: false, commit: false, owned: false };

/** The segments that are none: a client takes the last two out of a path. */
const PASSED_OVER: ReadonlySet<string> = new Set(['', '.', '..']);

/**
 * `read` with its last word, what follows its last white space, as `marker`: a word cut short is
 * read as nothing else could be.
 */
function withoutLastWord(read: string, marker: string): string {
    const characters = Array.from(read);
    let start = characters.length;
    while (start > 0 && !isWhite(String(characters[start - 1]))) {
        start -= 1;
    }
    return start < characters.length ? `${characters.slice(0, start).join('')}${marker}` : read;
}

/**
 * What stands in front of the `@` in `standing` where a commit's hash follows it, as in
 * `/actions/checkout@<hash>`, and otherwise all of it. After the name of a credential, forty
 * hexadecimal digits are that credential, and what is in front may be one itself. It is asked of a
 * segment behind another alone, as what none is in front of is a login as likely.
 */
function beforeACommit(standing: string): string {
    const at = standing.lastIndexOf('@');
    const name = standing.slice(0, Math.max(at, 0));
    return name !== '' && isACommit(standing.slice(at + 1)) && !namesAKey(name) ? name : standing;
}

/**
 * Keeps a credential out of anything an operator is shown.
 *
 * A service that fails while authenticating says so with the credential in hand, and that sentence
 * becomes an error's detail, a condition and a notification. So the withholding happens at the one
 * place every such sentence passes through, rather than at each place that makes one.
 *
 * Two shapes arrive here, told apart by shape. A settings line is a name, a separator and a value,
 * and its name is one word with a value after it. A sentence has a colon in it because English
 * does, and reading the front of a sentence as a name is how a diagnosis loses its diagnosis. So
 * where there is a name to read, the name decides and withholding is the default; where there is
 * none, only the narrow rules that read as configuration wherever they appear fire.
 *
 * What a caller chooses is the marker, and the list a settings line is read against, never the
 * splitting: one line cannot be read as a setting in one place and as a sentence in another.
 */
export class Withholder {
    /** What is shown in place of a value. */
    readonly marker: string;

    /**
     * The rules, showing `marker` in place of a value, which is `[REDACTED]` where none is
     * given. Nothing where the marker is blank: a value replaced by nothing reads as a value
     * that was never there.
     */
    static of(): Withholder;
    static of(marker: string): Withholder | undefined;
    static of(marker: string = REDACTED): Withholder | undefined {
        return trimmedWhite(marker) === '' ? undefined : new Withholder(marker);
    }

    /** Whether what only may be a credential is withheld too, as {@link Withholder.strict} says. */
    readonly isStrict: boolean;

    private constructor(marker: string, isStrict = false) {
        this.marker = marker;
        this.isStrict = isStrict;
    }

    /**
     * The same rules, withholding what only may be a credential as well, for a surface where one
     * shown costs more than a name lost:
     *
     * - a path segment that holds a credential's word anywhere names the next one: `/rsskey/<key>`
     *   and `/tokenauth/<token>`, and so `/keyboard/layout` too;
     * - every run of 20 ASCII letters and digits or more that holds both is withheld wherever it
     *   stands, in a path with its whole segment. A commit's hash and words joined with a number
     *   are such runs.
     *
     * Whatever the rules withhold without this, they withhold with it.
     */
    strict(): Withholder {
        return new Withholder(this.marker, true);
    }

    /**
     * One line of prose as it is safe to show, with the marker words answering about names: the
     * door for text no allow-list can answer for.
     */
    withheld(line: string): string {
        return this.withheldBy(line, (name) => !isSecret(name));
    }

    /** Every line of `text`, each withheld where it carries a credential. */
    withheldText(text: string): string {
        return lines(text)
            .map((line) => this.withheld(line))
            .join('\n');
    }

    /**
     * At most `most` characters of `said`, withheld before it is cut, so that a credential the cut
     * goes through is withheld whole: a URL's password is known by the `@` after it, which a cut
     * before it takes away. A character is a code point, as Rust counts one, of `said` read as its
     * UTF-8, half a character as U+FFFD. It throws a `RangeError` where `most` is no count: a whole
     * number, and not negative.
     *
     * A credential that starts inside the excerpt ends within a few hundred characters of it, so
     * four times as many, and 1024 at the least, are withheld before the cut. Where `said` goes on
     * past them, the last word they hold, which that end cuts, is withheld whole: a JWT is known by
     * the `.` after its claims, which is not read. The cut is withheld again: what reads as a
     * sentence whole, such as `Session: a b`, can read as a credential cut short, and is withheld
     * as one, which may make the excerpt longer.
     */
    excerpt(said: string, most: number): string {
        const [count] = counts(most);
        const whole = wellFormed(said);
        const read = first(whole, Math.max(4 * count, 1024));
        const ahead = read.length < whole.length ? withoutLastWord(read, this.marker) : read;
        return this.withheldText(first(this.withheldText(ahead), count));
    }

    /**
     * One line as it is safe to show: a setting whose name is not vouched for keeps its name and
     * loses its value.
     *
     * The separator is whichever of `:` and `=` comes first, because either can appear inside the
     * other's value. What stands before it is a name only where it is one and what follows is a
     * value rather than a clause; a sentence is read for the credentials inside it instead.
     */
    withheldBy(given: string, vouchedFor: (name: string) => boolean): string {
        return this.withoutRuns(this.withheldLine(given, vouchedFor));
    }

    /** {@link Withholder.withheldBy}, but for the runs a strict reading withholds. */
    private withheldLine(given: string, vouchedFor: (name: string) => boolean): string {
        // A JWT is known by its shape wherever it stands, before the line is read for a name:
        // no list vouches for one.
        const line = withoutJwts(given, this.marker);
        const at = line.search(/[:=]/);
        if (at < 0) {
            // Only the query of a path can hold a key here, and a line that loses none keeps its
            // white space.
            const isAsked = this.words(line).some((word) => this.withoutAsked(word) !== word);
            return isAsked ? this.withheldWithin(line) : line;
        }
        const [name, separator, value] = [line.slice(0, at), line.charAt(at), line.slice(at + 1)];
        // A name with nothing after it opens a block, and a value an earlier pass withheld has
        // nothing left to take.
        if (this.alreadyWithheld(value)) {
            return line;
        }
        const named = trimmedWhite(name);
        if (hidesTheLine(named)) {
            return `${name}${separator} ${this.marker}`;
        }
        if (!readsAsName(named) || !readsAsSetting(named, value) || vouchedFor(named)) {
            return this.withheldWithin(line);
        }
        return `${name}${separator} ${this.marker}`;
    }

    /**
     * A value with anything after its question mark withheld: an address is worth showing and the
     * key riding in its query string is not, and which parameter holds it cannot be told.
     */
    withoutQuery(value: string): string {
        const [address] = cut(value, '?') ?? [];
        return address === undefined ? value : `${address}?${this.marker}`;
    }

    /**
     * A value with every place a URL can carry a credential in withheld: the query, a fragment of
     * parameters, the login in front of each host, a path segment that is a key or a JWT, and the
     * parameters of one.
     */
    withoutCredentials(value: string): string {
        const shown = withinPath(this.addressed(value), (path) => this.withoutGiven(path));
        return this.withoutRuns(this.withoutFragment(this.withoutQuery(shown)));
    }

    /**
     * `shown`, what the rules left of a text, without the runs that only may be a key, where the
     * reading is strict. The marker is the project's own, whatever it holds.
     */
    private withoutRuns(shown: string): string {
        return this.isStrict
            ? shown
                  .split(this.marker)
                  .map((part) => withoutRuns(part, this.marker))
                  .join(this.marker)
            : shown;
    }

    /** Whether `standing` holds a run that a strict reading takes for a key. */
    private holdsARun(standing: string): boolean {
        return this.isStrict && holdsARun(standing);
    }

    /**
     * A path held without the address it is of, such as a request's target, with every place it can
     * carry a credential in withheld, as {@link Withholder.withoutCredentials} withholds them in
     * the whole address. A text that opens with no `/` may be an address written without its
     * scheme, so what stands before an `@` in it goes as a login does.
     */
    pathWithoutCredentials(path: string): string {
        const rest = loginWithoutScheme(path);
        const shown = this.withoutGiven(this.withoutKeys(this.withoutLogins(rest ?? path)));
        const login = rest === undefined ? '' : this.marker;
        return this.withoutRuns(`${login}${this.withoutParameters(this.withoutQuery(shown))}`);
    }

    /**
     * A value with a fragment of parameters withheld wholesale, as a query is: a sign-in hands its
     * token back to a page after the `#`. Only in an address, and whole only where the fragment
     * holds a parameter or a key, since `#top` is a place on a page.
     */
    private withoutFragment(value: string): string {
        // A value without a `#` is as it was with its parameters withheld too.
        const address = String(value.split('#', 1));
        return address.includes('://') ? this.withoutParameters(value) : value;
    }

    /** The value with what follows its `#` as {@link Withholder.shownBehind} shows it. */
    private withoutParameters(value: string): string {
        const parted = cut(value, '#');
        if (parted === undefined) {
            return value;
        }
        const [address, fragment] = parted;
        return `${address}#${this.shownBehind(fragment)}`;
    }

    /**
     * What is shown of what follows the `?` or the `#` of an address: nothing of it where it holds a
     * parameter or a key, and the rest of a path where it opens as one. A page that is a whole
     * application writes its routes there, as `#/reset-token/<token>` or `#!/reset-token/<token>`.
     */
    private shownBehind(behind: string): string {
        const standing = read(behind);
        const isCredential =
            standing.includes('=') || readsAsKey(standing) || this.holdsARun(standing);
        if (isCredential) {
            return this.marker;
        }
        if (!/^!?\//u.test(standing)) {
            return behind;
        }
        // A `!` in front of the path is a segment that names nothing.
        return this.withoutKeys(behind);
    }

    /** The value with the login and the path keys of its addresses withheld. */
    private addressed(value: string): string {
        return withinPath(this.withoutLogins(value), (path) => this.withoutKeys(path));
    }

    /**
     * The value with the login in front of every host in it withheld, whole: a token can be the
     * name. Every address and not only the first, since a value can be a list of them or carry one
     * inside another's path. Such a one may be percent-encoded, and so may the `@` that closes a
     * login, so each is found in what the value stands for, and what is not withheld is kept as it
     * is written.
     */
    private withoutLogins(value: string): string {
        const standsFor = read(value);
        const written = new Logins(value);
        const standing = new Logins(standsFor);
        let [shown, kept, raw, stood] = ['', 0, 0, 0];
        for (
            let found = standsFor.indexOf('://');
            found >= 0;
            found = standsFor.indexOf('://', stood)
        ) {
            const opens = found + '://'.length;
            raw = writtenAt(value, opens - stood, raw);
            stood = opens;
            let at = written.ends(raw);
            const ends = at === undefined ? standing.ends(stood) : undefined;
            if (ends !== undefined) {
                const closes = writtenAt(value, ends - stood, raw);
                // Its segment is read up to the next address, whose own it is not.
                const following = standsFor.indexOf('://', ends);
                const stops =
                    following === -1 ? value.length : writtenAt(value, following - ends, closes);
                const segment = value.slice(raw, Math.min(stops, written.path(closes)));
                at = inGiven(segment, closes - raw) ? undefined : closes;
            }
            if (at !== undefined) {
                shown += value.slice(kept, raw) + this.marker;
                stood += read(value.slice(raw, at)).length;
                kept = at;
                raw = at;
            }
        }
        return shown + value.slice(kept);
    }

    /**
     * `path`, with its query and its fragment, with every segment that is a key withheld: one after
     * a segment that names a credential, and one that is long and dense enough to read as a key on
     * its own. A segment is read by what it stands for, so `bot<id>%3A<token>` is the key that
     * `bot<id>:<token>` is, and is withheld as it is written.
     */
    private withoutKeys(path: string): string {
        const ends = path.search(/[?#]/u);
        const tail = ends === -1 ? '' : path.slice(ends);
        let announced: Announced = NOTHING;
        const segments = withoutJwts(path.slice(0, path.length - tail.length), this.marker)
            .split('/')
            .map((segment) => {
                const [name, opener, given] = nameAndGiven(segment);
                // An empty segment is none, nor is one a client takes out, and stands between a
                // name and its credential.
                if (PASSED_OVER.has(read(name))) {
                    return segment;
                }
                // What follows a credential's name is the credential, whole, whatever it says, but
                // for another name.
                if (announced.credential && !isAKeyName(name)) {
                    announced = NOTHING;
                    return `${this.withheldPiece(name)}${opener}${given}`;
                }
                // A `/` that is percent-encoded parts a name as one does a path.
                const isSuspect = announced.suspect && !isAKeyName(name);
                const shown = name.split(/(%2F)/i).map((piece, at) => {
                    const standing = read(piece);
                    if (at % 2 === 1 || PASSED_OVER.has(standing)) {
                        return piece;
                    }
                    const [isKeyed, next] = this.asked(standing, announced);
                    announced = next;
                    return isKeyed ? this.withheldPiece(piece) : piece;
                });
                if (isSuspect) {
                    // It goes whole, and what it says of the next is what it says to every reading.
                    announced = { ...announced, suspect: false };
                    return `${this.withheldPiece(name)}${opener}${given}`;
                }
                return `${shown.join('')}${opener}${given}`;
            });
        return `${segments.join('/')}${tail}`;
    }

    /** `piece` of a path, a credential, withheld, or as it is where an earlier pass withheld it. */
    private withheldPiece(piece: string): string {
        return this.alreadyWithheld(read(piece)) ? piece : this.marker;
    }

    /**
     * Whether `standing`, a part of a path, is a credential, by itself or by what is `announced` in
     * front of it, and what it says of the next. Where only a strict reading withholds it, it says
     * what it does without that reading.
     */
    private asked(standing: string, announced: Announced): readonly [boolean, Announced] {
        const isNamed = !isAKeyName(standing);
        const isSure =
            (announced.credential && isNamed) ||
            readsAsKey(announced.owned ? beforeACommit(standing) : standing, announced.commit) ||
            (isLongEnough(standing) && withoutJwts(standing, this.marker) !== standing);
        const isKeyed = isSure || (announced.suspect && isNamed) || this.holdsARun(standing);
        const next = {
            credential: !isSure && namesAKey(standing),
            suspect: this.isStrict && !isKeyed && holdsACredentialWord(standing),
            commit: !isSure && namesACommit(standing),
            owned: !isSure,
        };
        return [isKeyed, next];
    }

    /**
     * `path`, with its query and its fragment, with the parameters of each of its segments withheld.
     *
     * For a value that is a URL, and no part of {@link Withholder.withheld}: in prose, what follows
     * a `;` is as often the next pair of a connection string, which is read by its name.
     */
    private withoutGiven(path: string): string {
        const ends = path.search(/[?#]/u);
        const tail = ends === -1 ? '' : path.slice(ends);
        const segments = path
            .slice(0, path.length - tail.length)
            .split('/')
            .map((segment) => {
                const [name, opener] = nameAndGiven(segment);
                return opener === '' ? name : `${name}${opener}${this.marker}`;
            });
        return `${segments.join('/')}${tail}`;
    }

    /**
     * Whether `value` holds nothing left to withhold: it is the marker, left by an earlier pass over
     * the same text, or nothing at all.
     *
     * It is the whole marker and never a front of it. A project words its own, and a front of one
     * made of letters is a password somebody has: under a marker of `hidden`, `password: hid` holds
     * one. A marker an excerpt cut short is written whole again.
     */
    private alreadyWithheld(value: string): boolean {
        const shown = trimmedWhite(value);
        return shown === '' || shown === trimmedWhite(this.marker);
    }

    /**
     * The words of `line`, where the marker is part of one word, white space and all: read word by
     * word, a marker of several words is withheld in half, and grows on every pass.
     */
    private words(line: string): string[] {
        const marker = trimmedWhite(this.marker);
        const words: string[] = [];
        let start = 0;
        let at = 0;
        for (let character = line.charAt(0); character !== ''; character = line.charAt(at)) {
            if (line.startsWith(marker, at)) {
                at += marker.length;
                continue;
            }
            // Every white space is one unit of UTF-16.
            if (isWhite(character)) {
                words.push(line.slice(start, at));
                start = at + 1;
            }
            at += 1;
        }
        words.push(line.slice(start));
        return words.filter((word) => word !== '');
    }

    /**
     * A line of prose, with any credential in it withheld: a query wholesale, a login or a key in
     * an address, a header whose value is a credential with the rest of the line, and a field
     * written out mid-sentence. A line that needed nothing is returned as it came, and one that
     * did is rebuilt from its words.
     *
     * The rules for one word are applied in turn, each to what the one before it left, rather than
     * the first that matches answering alone: each shows the rest of the word as it was written,
     * and the rest can hold what another rule is for. In `https://ana:<password>@host/v1?apikey=`
     * the setting rule shows everything in front of its equals sign as a name, password and all.
     * So the address rules go first, the setting rule next, then each pair of the word, since the
     * setting rule reads only its first name, and the query and fragment rules last, which leaves
     * nothing for a second pass to take.
     */
    private withheldWithin(line: string): string {
        const safe: string[] = [];
        let redactNext = false;
        for (const token of this.words(line)) {
            if (redactNext) {
                redactNext = false;
                safe.push(this.alreadyWithheld(token) ? token : this.marker);
                continue;
            }
            const header = token.endsWith(':') ? token.slice(0, -1) : undefined;
            if (header !== undefined && hidesTheLine(header)) {
                safe.push(token, this.marker);
                break;
            }
            const addressed = this.addressed(token);
            const set = this.joined(addressed) ?? addressed;
            const paired = this.paired(set);
            const shown = this.withoutAsked(this.withoutFragment(this.queried(paired) ?? paired));
            if (shown !== token) {
                safe.push(shown);
                continue;
            }
            // `api_key: abc123`, where what stands in front of the colon is a field's name and not
            // a sentence's word.
            redactNext = header !== undefined && isSecret(header) && namesAField(header);
            safe.push(token);
        }
        const rebuilt = safe.join(' ');
        return rebuilt.includes(this.marker) ? rebuilt : line;
    }

    /**
     * One token that is a whole setting, `api_key=abc123` or `api_key:abc123`, withheld.
     *
     * The value starts at the first `:` or `=` whose name is secret, whichever of the two that is:
     * a key in base64 ends on `=`, and the colon after an address's scheme names nothing while an
     * equals sign further on does.
     */
    private joined(token: string): string | undefined {
        const at = [token.indexOf(':'), token.indexOf('=')]
            .filter((found) => found !== -1)
            .sort((one, other) => one - other)
            .find((found) => isSecret(token.slice(0, found)));
        if (at === undefined) {
            return undefined;
        }
        return !this.alreadyWithheld(token.slice(at + 1))
            ? `${token.slice(0, at + 1)}${this.marker}`
            : undefined;
    }

    /**
     * A word of pairs, `a=1&token=<token>`, with the value of every pair whose name is secret
     * withheld: each piece between `&` or `;` is asked as a setting of its own.
     */
    private paired(word: string): string {
        return word.replace(/[^&;]+/g, (pair) => this.joined(pair) ?? pair);
    }

    /** One token carrying a query of parameters, with the query withheld wholesale. */
    private queried(token: string): string | undefined {
        return cut(token, '?')?.[1].includes('=') === true ? this.withoutQuery(token) : undefined;
    }

    /**
     * One token with the query of an address in it as a fragment is shown, where no parameter says
     * that it is one, and with the query of a path alone withheld where it asks a key. What stands in
     * front of a `?` is such a path where a `/` is in it, and no backslash after that.
     */
    private withoutAsked(token: string): string {
        const parted = cut(token, '?');
        if (parted === undefined) {
            return token;
        }
        const [front, rest] = parted;
        if (front.includes('://')) {
            const query = String(rest.split('#', 1));
            return `${front}?${this.shownBehind(query)}${rest.slice(query.length)}`;
        }
        // A path may stand in JSON, or in JSON within JSON, where a quote or a backslash ends it.
        const query = String(rest.split(/[#"\\]/, 1));
        const isPath = front.lastIndexOf('/') > front.lastIndexOf('\\');
        return isPath && this.asksAKey(read(query))
            ? `${front}?${this.marker}${rest.slice(query.length)}`
            : token;
    }

    /**
     * Whether `query`, a path's, holds a parameter whose name is secret, or reads as a key where it
     * is no route of a page. A word behind a `?` in prose is neither.
     */
    private asksAKey(query: string): boolean {
        const holdsAKey = query.split(/[&;]/).some((pair) => this.joined(pair) !== undefined);
        return holdsAKey || (!/^!?\//.test(query) && readsAsKey(query));
    }
}

/**
 * The lines of `text` as Rust reads them: cut at each line feed, without a carriage return before
 * it, and with no line after a last line feed. A carriage return that ends the text is kept, since
 * no line feed follows it.
 */
export function lines(text: string): string[] {
    const all = text.split('\n');
    // A split gives one piece at least.
    const last = String(all.pop());
    const ended = all.map((line) => (line.endsWith('\r') ? line.slice(0, -1) : line));
    return last === '' ? ended : [...ended, last];
}

const standard = Withholder.of();

/** One line of prose as it is safe to show. See {@link Withholder.withheld}. */
export function withheld(line: string): string {
    return standard.withheld(line);
}

/** One line, where `vouchedFor` says which names keep their values. */
export function withheldBy(line: string, vouchedFor: (name: string) => boolean): string {
    return standard.withheldBy(line, vouchedFor);
}

/** Every line of `text`, each withheld where it carries a credential. */
export function withheldText(text: string): string {
    return standard.withheldText(text);
}

/** At most `most` characters of `said`, withheld before it is cut. See {@link Withholder.excerpt}. */
export function excerpt(said: string, most: number): string {
    return standard.excerpt(said, most);
}

/** A value with anything after its question mark withheld. */
export function withoutQuery(value: string): string {
    return standard.withoutQuery(value);
}

/** A value with every place a URL can carry a credential in withheld. */
export function withoutCredentials(value: string): string {
    return standard.withoutCredentials(value);
}

/** `value` with its path as `shown` answers it, where it is an address with a path. */
function withinPath(value: string, shown: (path: string) => string): string {
    const address = parts(value);
    return address === undefined
        ? value
        : `${address.scheme}://${address.authority}/${shown(address.path)}`;
}

/**
 * The text of a URL, whole or not, with every place it can carry a credential in withheld:
 * {@link withoutCredentials} finds an address by its `://`, and what a caller holds as a URL is one
 * without it too.
 */
export function urlWithoutCredentials(url: string): string {
    if (hasScheme(url)) {
        return withoutCredentials(url);
    }
    if (url.startsWith('//')) {
        return withoutCredentials(`https:${url}`).slice('https:'.length);
    }
    return pathWithoutCredentials(url);
}

/**
 * A path held without the address it is of, with every place it can carry a credential in withheld.
 * See {@link Withholder.pathWithoutCredentials}.
 */
export function pathWithoutCredentials(path: string): string {
    return standard.pathWithoutCredentials(path);
}
