package io.nightworks.lunarlight.secret;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Given;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.List;
import java.util.function.Predicate;
import java.util.function.UnaryOperator;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.jspecify.annotations.Nullable;

/**
 * Keeps a credential out of what an operator is shown, such as the sentence a service failed with
 * while it signed in.
 *
 * <p>A line of settings is a name, a separator and a value, and there the name decides and
 * withholding is the default. A sentence has a colon in it because English does, so only what reads
 * as a setting wherever it stands is withheld from one, and it keeps its meaning.
 */
public final class Withholder {
    /** The rules, showing {@link Secret#REDACTED} in place of a value. */
    public static final Withholder STANDARD = new Withholder(Secret.REDACTED, false);

    /**
     * The shortest run that reads as a key where it is a segment of a path: longer than any word
     * or version a path is built from, and shorter than the keys services put there.
     */
    public static final int KEY_LENGTH = 20;

    /** The fewest characters {@link #excerpt} reads before it cuts. */
    private static final int READ_AHEAD = 1024;

    private static final Pattern ENCODED_SLASH = Pattern.compile("%2[Ff]");

    private static final int NONE = Logins.NONE;

    private final String marker;
    private final boolean strict;

    private Withholder(String marker, boolean strict) {
        this.marker = marker;
        this.strict = strict;
    }

    /**
     * The same rules, showing {@code marker} in place of a value.
     *
     * @throws LunarlightException of kind {@code request} where it is blank, since a value replaced
     *     by nothing reads as one that was never there
     */
    public static Withholder showing(String marker) {
        Given.here(marker, "marker");
        if (Characters.trimmed(marker).isEmpty()) {
            throw new LunarlightException(
                    LunarlightException.REQUEST, "a marker is something that is seen");
        }
        return new Withholder(marker, false);
    }

    /**
     * The same rules, withholding what only may be a credential as well, for a surface where one
     * shown costs more than a name lost. A segment of a path that holds a credential's word
     * anywhere names the next one, {@code /rsskey/<key>}, and so {@code /keyboard/layout} too. Every
     * run of {@link #KEY_LENGTH} ASCII letters and digits or more that holds both is withheld
     * wherever it stands, in a path with its whole segment.
     *
     * <p>Whatever the rules withhold without this, they withhold with it.
     */
    public Withholder strict() {
        return new Withholder(marker, true);
    }

    /** Whether what only may be a credential is withheld too, as {@link #strict} says. */
    public boolean isStrict() {
        return strict;
    }

    /** What the rules left of a text, without the runs that only may be a key. */
    private String withoutRuns(String shown) {
        if (!strict) {
            return shown;
        }
        StringBuilder safe = new StringBuilder();
        int start = 0;
        for (int at = shown.indexOf(marker); at >= 0; at = shown.indexOf(marker, start)) {
            safe.append(withoutRuns(shown.substring(start, at), marker)).append(marker);
            start = at + marker.length();
        }
        return safe.append(withoutRuns(shown.substring(start), marker)).toString();
    }

    /** {@code text} with each run of letters and digits that holds both as {@code marker}. */
    private static String withoutRuns(String text, String marker) {
        StringBuilder shown = new StringBuilder();
        int start = 0;
        for (int at = 0; at <= text.length(); at++) {
            if (at < text.length() && isLetterOrDigit(text.charAt(at))) {
                continue;
            }
            String run = text.substring(start, at);
            boolean digits = run.chars().anyMatch(one -> one <= '9');
            boolean letters = run.chars().anyMatch(one -> one > '9');
            shown.append(run.length() >= KEY_LENGTH && digits && letters ? marker : run);
            if (at < text.length()) {
                shown.append(text.charAt(at));
            }
            start = at + 1;
        }
        return shown.toString();
    }

    private static boolean isLetterOrDigit(char one) {
        return '0' <= one && one <= '9' || 'A' <= one && one <= 'Z' || 'a' <= one && one <= 'z';
    }

    /** Whether {@code standing} holds a run that a strict reading takes for a key. */
    private boolean holdsARun(String standing) {
        return strict && !withoutRuns(standing, "").equals(standing);
    }

    /** One line as it is safe to show. */
    public String withheld(String line) {
        return withheld(line, name -> !SettingNames.isSecret(name));
    }

    /** Every line of {@code text} as it is safe to show. */
    public String withheldText(String text) {
        Given.here(text, "text");
        List<String> lines = new ArrayList<>(Arrays.asList(text.split("\n", -1)));
        int last = lines.size() - 1;
        for (int at = 0; at < last; at++) {
            String line = lines.get(at);
            boolean returned = line.endsWith("\r");
            lines.set(at, returned ? line.substring(0, line.length() - 1) : line);
        }
        if (lines.get(last).isEmpty()) {
            lines.remove(last);
        }
        lines.replaceAll(this::withheld);
        return String.join("\n", lines);
    }

    /**
     * At most {@code most} characters of {@code said}, withheld before it is cut and again after,
     * so a credential the cut goes through is withheld whole. The second time may make it longer:
     * what reads as a sentence whole, such as {@code Session: a b}, can read as a credential cut
     * short.
     *
     * <p>A credential can still run past what is read: a JWT of a few kilobytes is known by the
     * {@code .} after its claims, which is not read. So where {@code said} goes on past what is
     * read, its last word, which that end cuts, is withheld whole wherever the excerpt reaches into
     * it.
     *
     * @throws LunarlightException of kind {@code request} where {@code most} is below nothing
     */
    public String excerpt(String said, int most) {
        Given.here(said, "said");
        if (most < 0) {
            throw new LunarlightException(
                    LunarlightException.REQUEST, "an excerpt is not shorter than nothing");
        }
        String read = first(said, Math.max(4L * most, READ_AHEAD));
        if (read.length() < said.length()) {
            read = withoutLastWord(read);
        }
        return withheldText(first(withheldText(read), most));
    }

    /**
     * {@code read} with its last word, what follows its last white space, as the marker: a word cut
     * short is read as nothing else could be.
     */
    private String withoutLastWord(String read) {
        int start = read.length();
        // White space is one unit of UTF-16 each.
        while (start > 0 && !Characters.isWhite(read.charAt(start - 1))) {
            start--;
        }
        return start < read.length() ? read.substring(0, start) + marker : read;
    }

    private static String first(String text, long most) {
        int characters = (int) Math.min(most, text.codePointCount(0, text.length()));
        return text.substring(0, text.offsetByCodePoints(0, characters));
    }

    /**
     * One line as it is safe to show: a setting whose name {@code vouchedFor} does not take keeps
     * its name and loses its value.
     */
    public String withheld(String line, Predicate<String> vouchedFor) {
        Given.here(line, "line");
        Given.here(vouchedFor, "vouchedFor");
        return withoutRuns(withheldLine(line, vouchedFor));
    }

    /** As {@link #withheld(String, Predicate)}, but for the runs a strict reading withholds. */
    private String withheldLine(String line, Predicate<String> vouchedFor) {
        // No list vouches for a JWT, which is known by its shape.
        String safe = withoutTokens(line);
        int at = Characters.indexOr(safe, one -> one == ':' || one == '=');
        if (at == safe.length()) {
            // Only a path's query can hold a key here, and a line that loses none is kept with
            // its white space.
            boolean asked =
                    wordsOf(safe).stream().anyMatch(word -> !withoutAsked(word).equals(word));
            return asked ? withheldWithin(safe) : safe;
        }
        String value = safe.substring(at + 1);
        // A name with nothing after it opens a block.
        if (isWithheld(value)) {
            return safe;
        }
        String name = Characters.trimmed(safe.substring(0, at));
        boolean kept =
                !SettingNames.hidesTheLine(name)
                        && (!readsAsName(name)
                                || !readsAsSetting(name, value)
                                || vouchedFor.test(name));
        return kept ? withheldWithin(safe) : safe.substring(0, at + 1) + " " + marker;
    }

    /** Whether text is written the way a setting is named: one word. */
    private static boolean readsAsName(String text) {
        return !text.isEmpty()
                && text.codePoints()
                        .allMatch(
                                one ->
                                        Characters.isAlphabetic(one)
                                                || Characters.isNumeric(one)
                                                || one == '_'
                                                || one == '-'
                                                || one == '.');
    }

    /**
     * Whether a name and what follows it read as a setting rather than as a sentence. A
     * credential's name, whole and in small letters, is one whatever follows it: {@code password:
     * correct horse battery} is a passphrase, and nobody opens a sentence with a small letter.
     */
    private static boolean readsAsSetting(String name, String value) {
        return namesAField(name) || words(value).size() == 1 || isASmallKeyName(name);
    }

    /** Whether {@code name} is, whole, a credential's name and opens with a small letter. */
    private static boolean isASmallKeyName(String name) {
        return !name.isEmpty()
                && Characters.isLowercase(name.codePointAt(0))
                && SettingNames.isAKeyName(name);
    }

    /**
     * Whether a word reads as the name of a field rather than as a word of a sentence: it carries a
     * separator, it shouts, or it changes case within itself.
     */
    private static boolean namesAField(String word) {
        int[] characters = word.codePoints().toArray();
        for (int at = 0; at < characters.length; at++) {
            if (!Characters.isAlphabetic(characters[at])
                    || at > 0 && !Characters.isLowercase(characters[at])) {
                return true;
            }
        }
        return false;
    }

    private static List<String> words(String text) {
        List<String> words = new ArrayList<>();
        int start = 0;
        // White space is one unit of UTF-16 each.
        for (int at = 0; at <= text.length(); at++) {
            if (at < text.length() && !Characters.isWhite(text.charAt(at))) {
                continue;
            }
            if (at > start) {
                words.add(text.substring(start, at));
            }
            start = at + 1;
        }
        return words;
    }

    /**
     * Whether {@code value} holds nothing left to withhold: it is the marker an earlier pass left, or
     * nothing at all.
     *
     * <p>It is the whole marker and never a front of it: a project words its own, and under a marker
     * of {@code hidden}, {@code password: hid} holds a password. A marker an excerpt cut short is
     * written whole again.
     */
    private boolean isWithheld(String value) {
        String shown = Characters.trimmed(value);
        return shown.isEmpty() || shown.equals(Characters.trimmed(marker));
    }

    /**
     * The words of {@code line}, where the marker is part of one word, white space and all: read
     * word by word, a marker of several words is withheld in half, and grows on every pass.
     */
    private List<String> wordsOf(String line) {
        String mark = Characters.trimmed(marker);
        List<String> words = new ArrayList<>();
        int start = 0;
        int at = 0;
        while (at < line.length()) {
            if (line.startsWith(mark, at)) {
                at += mark.length();
                continue;
            }
            if (Characters.isWhite(line.charAt(at))) {
                words.add(line.substring(start, at));
                start = at + 1;
            }
            at++;
        }
        words.add(line.substring(start));
        words.removeIf(String::isEmpty);
        return words;
    }

    private String withoutTokens(String text) {
        StringBuilder shown = new StringBuilder();
        int at = 0;
        for (Jwt token = Jwt.in(text, 0); token != null; token = Jwt.in(text, at)) {
            shown.append(text, at, token.start).append(marker);
            at = token.end;
        }
        return shown.append(text, at, text.length()).toString();
    }

    /** {@code address} with what follows its question mark withheld. */
    public String withoutQuery(String address) {
        Given.here(address, "address");
        int at = address.indexOf('?');
        return at < 0 ? address : address.substring(0, at + 1) + marker;
    }

    /**
     * {@code address} with every place a URL can carry a credential in withheld: its query, a
     * fragment that holds a parameter or a key, the login in front of its host, and in its path a
     * segment that is a key and the parameters of one.
     */
    public String withoutCredentials(String address) {
        Given.here(address, "address");
        String shown = withinPath(addressed(address), this::withoutGiven);
        return withoutRuns(withoutFragment(withoutQuery(shown)));
    }

    /**
     * The text of a URL, whole or not: one without its scheme, a path alone, or one written
     * wrongly loses the same places, as an error that refuses it shows it.
     */
    String urlWithoutCredentials(String url) {
        if (hasScheme(url)) {
            return withoutCredentials(url);
        }
        return url.startsWith("//")
                ? withoutCredentials("https:" + url).substring("https:".length())
                : pathWithoutCredentials(url);
    }

    /**
     * {@code path} without the address it is of, such as a request's target, with every place it
     * can carry a credential in withheld. A login in front of a host goes too where the text opens
     * with no {@code /}, as an address written without its scheme does.
     */
    public String pathWithoutCredentials(String path) {
        Given.here(path, "path");
        int at = Login.withoutScheme(path);
        String login = at == NONE ? "" : marker;
        String rest = at == NONE ? path : path.substring(at);
        String shown = withoutGiven(withoutKeys(withoutLogins(rest)));
        return withoutRuns(login + withoutParameters(withoutQuery(shown)));
    }

    private static boolean hasScheme(String url) {
        int ends = url.indexOf("://");
        return ends != NONE && Login.isScheme(url.substring(0, ends));
    }

    /** A fragment withheld in an address, as a {@code #} in prose is a number or a language. */
    private String withoutFragment(String value) {
        int at = value.indexOf('#');
        return value.lastIndexOf("://", at - 3) >= 0 ? withoutParameters(value) : value;
    }

    /** What follows a {@code #} as {@link #shownBehind} shows it. */
    private String withoutParameters(String value) {
        int at = value.indexOf('#');
        return at < 0
                ? value
                : value.substring(0, at + 1) + shownBehind(value.substring(at + 1));
    }

    /**
     * What is shown of what follows the {@code ?} or the {@code #} of an address: nothing of it
     * where it holds a parameter or is a key, and the rest of a path where it opens as one. A page
     * that is a whole application writes its routes there: {@code #/reset-token/<token>} or
     * {@code #!/reset-token/<token>}.
     */
    private String shownBehind(String behind) {
        String standing = Escaped.read(behind);
        if (standing.contains("=") || Drawn.isKey(standing, false) || holdsARun(standing)) {
            return marker;
        }
        if (!standing.startsWith("/") && !standing.startsWith("!/")) {
            return behind;
        }
        // The `!` is no segment of the path.
        int path = behind.startsWith("!") ? 1 : 0;
        return behind.substring(0, path) + withoutKeys(behind.substring(path));
    }

    private String addressed(String value) {
        return withinPath(withoutLogins(value), this::withoutKeys);
    }

    /** {@code value} with its path as {@code shown} answers it, where it is an address with one. */
    private static String withinPath(String value, UnaryOperator<String> shown) {
        int scheme = value.indexOf("://");
        if (scheme == NONE) {
            return value;
        }
        int host = scheme + "://".length();
        // A slash in a query or a fragment opens no path.
        int path = host + Characters.indexOr(value.substring(host), Logins::opensPath);
        if (!value.startsWith("/", path)) {
            return value;
        }
        return value.substring(0, path + 1) + shown.apply(value.substring(path + 1));
    }

    /** Where the query or the fragment of {@code path} opens, or its end. */
    private static int tail(String path) {
        return Characters.indexOr(path, one -> one == '?' || one == '#');
    }

    /**
     * The value with the login in front of every host in it withheld whole, name and all. An
     * address inside another's path may be percent-encoded, so each is found in what the value
     * stands for, and what is not withheld is kept as it is written.
     */
    private String withoutLogins(String value) {
        StringBuilder shown = new StringBuilder();
        String read = Escaped.read(value);
        Logins written = new Logins(value);
        Logins standing = new Logins(read);
        int kept = 0;
        int raw = 0;
        int stood = 0;
        for (int found = read.indexOf("://"); found >= 0; found = read.indexOf("://", stood)) {
            int opens = found + "://".length();
            raw = Escaped.writtenAt(value, opens - stood, raw);
            stood = opens;
            int at = written.ends(raw);
            int ends = at == NONE ? standing.ends(stood) : NONE;
            if (ends != NONE) {
                int closes = Escaped.writtenAt(value, ends - stood, raw);
                // Its segment is read up to the next address, whose own it is not.
                int following = read.indexOf("://", ends);
                int stops =
                        following == NONE
                                ? value.length()
                                : Escaped.writtenAt(value, following - ends, closes);
                String segment = value.substring(raw, Math.min(stops, written.path(closes)));
                at = Login.isGiven(segment, closes - raw) ? NONE : closes;
            }
            if (at != NONE) {
                shown.append(value, kept, raw).append(marker);
                stood += Escaped.read(value.substring(raw, at)).length();
                kept = at;
                raw = at;
            }
        }
        return shown.append(value, kept, value.length()).toString();
    }

    /**
     * {@code path}, with its query and its fragment, with every segment that is a key withheld. One
     * is read by what it stands for, and withheld as it is written. What follows the name of a
     * credential is that credential, whole, whatever it says, but for another name.
     */
    private String withoutKeys(String path) {
        int ends = tail(path);
        String[] segments = withoutTokens(path.substring(0, ends)).split("/", -1);
        Announced announced = new Announced();
        for (int at = 0; at < segments.length; at++) {
            int given = Segment.given(segments[at]);
            String name = segments[at].substring(0, given);
            if (isPassedOver(Escaped.read(name))) {
                continue;
            }
            String shown;
            if (announced.credential && !SettingNames.isAKeyName(name)) {
                announced = new Announced();
                shown = withheldPiece(name);
            } else if (announced.suspect && !SettingNames.isAKeyName(name)) {
                // It goes whole, and what it says of the next is what it says to every reading.
                withoutPieces(name, announced);
                announced.suspect = false;
                shown = withheldPiece(name);
            } else {
                shown = withoutPieces(name, announced);
            }
            segments[at] = shown + segments[at].substring(given);
        }
        return String.join("/", segments) + path.substring(ends);
    }

    /**
     * The name of a segment with every part of it that is a key withheld: a {@code /} that is
     * percent-encoded parts it as one does a path. {@code announced} is what the part in front says
     * of the next.
     */
    private String withoutPieces(String name, Announced announced) {
        StringBuilder shown = new StringBuilder();
        int start = 0;
        Matcher slash = ENCODED_SLASH.matcher(name);
        while (slash.find()) {
            shown.append(withoutKey(name.substring(start, slash.start()), announced));
            shown.append(slash.group());
            start = slash.end();
        }
        return shown.append(withoutKey(name.substring(start), announced)).toString();
    }

    private String withoutKey(String piece, Announced announced) {
        String standing = Escaped.read(piece);
        boolean keyed = !isPassedOver(standing) && isKeyed(standing, announced);
        return keyed ? withheldPiece(piece) : piece;
    }

    /** A credential in a path withheld, or as it is where an earlier pass withheld it. */
    private String withheldPiece(String piece) {
        return isWithheld(Escaped.read(piece)) ? piece : marker;
    }

    /**
     * Whether a part of a path is a credential, by itself or by what is {@code announced} in front
     * of it, which is then what it says of the next. Where only a strict reading withholds it, it
     * says what it does without that reading.
     */
    private boolean isKeyed(String standing, Announced announced) {
        boolean named = !SettingNames.isAKeyName(standing);
        boolean sure =
                announced.credential && named
                        || Drawn.isKey(
                                announced.owned ? beforeACommit(standing) : standing,
                                announced.commit)
                        || Jwt.in(standing, 0) != null;
        boolean keyed = sure || announced.suspect && named || holdsARun(standing);
        announced.credential = !sure && SettingNames.namesAKey(standing);
        announced.suspect = strict && !keyed && SettingNames.holdsACredentialWord(standing);
        announced.commit = !sure && SettingNames.namesACommit(standing);
        announced.owned = !sure;
        return keyed;
    }

    /**
     * What stands in front of the {@code @} where a commit's hash follows it, as in {@code
     * /actions/checkout@<hash>}, and otherwise all of it. After the name of a credential, forty
     * hexadecimal digits are that credential, and what is in front may be one itself. It is asked
     * of a segment behind another alone, as what none is in front of is a login as likely.
     */
    private static String beforeACommit(String standing) {
        int at = standing.lastIndexOf('@');
        if (at < 1 || !Drawn.isACommit(standing.substring(at + 1))) {
            return standing;
        }
        String name = standing.substring(0, at);
        return SettingNames.namesAKey(name) ? standing : name;
    }

    /**
     * Whether a segment is none, and stands between a name and its credential: an empty one, or
     * one that a client takes out of a path.
     */
    private static boolean isPassedOver(String segment) {
        return segment.isEmpty() || segment.equals(".") || segment.equals("..");
    }

    /** What a segment of a path says of the next one. */
    private static final class Announced {
        /** That it is a credential. */
        private boolean credential;

        /**
         * That a strict reading takes it for one, which is kept apart: what the rules withhold
         * without that reading, they withhold with it.
         */
        private boolean suspect;

        /** That forty hexadecimal digits in it are a commit's hash. */
        private boolean commit;

        /** That it stands behind another that is shown, as a name behind its owner's does. */
        private boolean owned;
    }

    /**
     * {@code path}, with its query and its fragment, with the parameters of each segment withheld.
     * For what is a URL alone: in prose, what follows a {@code ;} is as often the next pair of a
     * connection string, which is read by its name.
     */
    private String withoutGiven(String path) {
        int ends = tail(path);
        String[] segments = path.substring(0, ends).split("/", -1);
        for (int at = 0; at < segments.length; at++) {
            String segment = segments[at];
            int given = Segment.given(segment);
            if (given < segment.length()) {
                int held = given + Segment.opener(segment, given);
                segments[at] = segment.substring(0, held) + marker;
            }
        }
        return String.join("/", segments) + path.substring(ends);
    }

    /** A line of prose, with any credential in it withheld, and as it came where none was. */
    private String withheldWithin(String line) {
        List<String> safe = new ArrayList<>();
        Iterator<String> words = wordsOf(line).iterator();
        boolean ended = false;
        while (words.hasNext() && !ended) {
            String word = words.next();
            String header = header(word);
            ended = header != null && SettingNames.hidesTheLine(header);
            String shown = ended ? word : withheldWord(word);
            safe.add(shown);
            boolean named = shown.equals(word) && namesACredential(header);
            if (ended) {
                safe.add(marker);
            } else if (named && words.hasNext()) {
                String value = words.next();
                safe.add(isWithheld(value) ? value : marker);
            }
        }
        String rebuilt = String.join(" ", safe);
        return rebuilt.contains(marker) ? rebuilt : line;
    }

    /** The name {@code word} is of a header or a setting, or none where no {@code :} ends it. */
    private static @Nullable String header(String word) {
        return word.endsWith(":") ? word.substring(0, word.length() - 1) : null;
    }

    /** Whether the word after {@code header}, which may be none, is a credential. */
    private static boolean namesACredential(@Nullable String header) {
        return header != null && SettingNames.isSecret(header) && namesAField(header);
    }

    /** One word with each rule for one applied in turn, to what the rule before it left. */
    private String withheldWord(String word) {
        String addressed = addressed(word);
        String set = set(addressed);
        String paired = paired(set == null ? addressed : set);
        int query = paired.indexOf('?');
        boolean queried = query >= 0 && paired.substring(query).contains("=");
        return withoutAsked(withoutFragment(queried ? withoutQuery(paired) : paired));
    }

    /**
     * One word with its query shown as far as no parameter says that it is one: of an address as a
     * fragment of it is, and of a path, as a log writes a request, whole but for a key.
     */
    private String withoutAsked(String word) {
        int at = word.indexOf('?');
        if (at == NONE) {
            return word;
        }
        String front = word.substring(0, at);
        String rest = word.substring(at + 1);
        if (front.contains("://")) {
            int ends = Characters.indexOr(rest, one -> one == '#');
            return front + "?" + shownBehind(rest.substring(0, ends)) + rest.substring(ends);
        }
        // A quote around a path ends its query, and a `\` past its last `/` makes source of it, and
        // no path.
        int ends = Characters.indexOr(rest, one -> one == '#' || one == '"' || one == '\\');
        boolean isPath = front.lastIndexOf('/') > front.lastIndexOf('\\');
        return isPath && asksAKey(Escaped.read(rest.substring(0, ends)))
                ? front + "?" + marker + rest.substring(ends)
                : word;
    }

    /**
     * Whether {@code query}, of a path in prose and read by what it stands for, holds a parameter
     * whose name is secret, or is a key. A route in it is none, as prose keeps a path.
     */
    private boolean asksAKey(String query) {
        boolean isRoute = query.startsWith("/") || query.startsWith("!/");
        boolean holdsAKey =
                Arrays.stream(query.split("[&;]", -1)).anyMatch(pair -> set(pair) != null);
        return holdsAKey || (!isRoute && Drawn.isKey(query, false));
    }

    /** A word that is a whole setting, such as {@code api_key=…}, withheld, or none. */
    private @Nullable String set(String word) {
        int colon = word.indexOf(':');
        int equals = word.indexOf('=');
        for (int at : new int[] {Math.min(colon, equals), Math.max(colon, equals)}) {
            if (at != NONE && SettingNames.isSecret(word.substring(0, at))) {
                String value = word.substring(at + 1);
                return isWithheld(value) ? null : word.substring(0, at + 1) + marker;
            }
        }
        return null;
    }

    /** A word of pairs, with the value of each whose name is secret withheld. */
    private String paired(String word) {
        StringBuilder shown = new StringBuilder();
        int start = 0;
        for (int at = 0; at <= word.length(); at++) {
            boolean ends = at == word.length();
            if (!ends && word.charAt(at) != '&' && word.charAt(at) != ';') {
                continue;
            }
            String pair = word.substring(start, at);
            String set = set(pair);
            shown.append(set == null ? pair : set);
            if (!ends) {
                shown.append(word.charAt(at));
            }
            start = at + 1;
        }
        return shown.toString();
    }
}
