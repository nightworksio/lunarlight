import Lunarlight

// Keeping a credential out of anything an operator is shown.
//
// A service that fails while authenticating says so with the credential in
// hand, and that sentence becomes an error's detail and a notification. So
// the withholding happens at the one place every such sentence passes
// through, rather than at each place that makes one.
//
// Two shapes arrive here, told apart by shape. A settings line is a name, a
// separator and a value, and its name is one word with a value after it. A
// sentence has a colon in it because English does, and reading the front of
// a sentence as a name is how a diagnosis loses its diagnosis. So where there
// is a name to read, the name decides and withholding is the default; where
// there is none, only the narrow rules that read as configuration wherever
// they appear fire.

/// The rules that take a credential out of another service's words, showing
/// a marker in place of a value.
///
/// What a caller chooses is the marker, never the splitting: one line cannot
/// be read as a setting in one place and as a sentence in another.
public struct Withholder: Sendable, Hashable {
    /// The shortest run that reads as a key where it stands as a path segment
    /// of its own.
    public static let keyLength = 20

    /// A JWT, as a pattern every language's reader reads alike: what may
    /// stand before it, a name of up to three words glued to it by `_` or
    /// `-`, then the token itself as the first group.
    public static let jwt =
        #"(?:^|\\(?:[nrt]|u[0-9A-Fa-f]{4})|%[0-9A-Fa-f]{2}|[^A-Za-z0-9_-])"#
        + #"(?:[A-Za-z0-9]*[_-]){0,3}?"#
        + #"(eyJ[A-Za-z0-9_-]{11,}\.(?:[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+"#
        + #"|eyJ[A-Za-z0-9_-]*\.[A-Za-z0-9_-]*))"#

    /// The rules, showing `[REDACTED]`.
    public static let standard = Withholder(unchecked: Secret.redacted, isStrict: false)

    /// What is shown in place of a value.
    public let marker: String

    /// Whether what only may be a credential is withheld too, as ``strict()``
    /// says.
    public let isStrict: Bool

    private let mark: [UInt8]

    private init(unchecked marker: String, isStrict: Bool) {
        self.marker = marker
        self.isStrict = isStrict
        self.mark = Array(marker.utf8)
    }

    /// The rules, showing `marker` in place of a value; `nil` where the
    /// marker is blank, as a value replaced by nothing reads as one that was
    /// never there.
    public init?(marker: String) {
        guard !trimmed(Array(marker.utf8)).isEmpty else { return nil }
        self.init(unchecked: marker, isStrict: false)
    }

    /// The same rules, withholding what only may be a credential as well, for
    /// a surface where one shown costs more than a name lost:
    ///
    /// - a path segment that holds a credential's word anywhere names the next
    ///   one: `/rsskey/<key>`, and so `/keyboard/layout` too;
    /// - every run of 20 ASCII letters and digits or more that holds both is
    ///   withheld wherever it stands, in a path with its whole segment.
    ///
    /// Whatever the rules withhold without this, they withhold with it.
    public func strict() -> Withholder { Withholder(unchecked: marker, isStrict: true) }

    /// What the rules left of a text, without the runs that only may be a key,
    /// where the reading is strict.
    private func withoutRuns(_ shown: [UInt8]) -> [UInt8] {
        guard isStrict else { return shown }
        var safe: [UInt8] = []
        var start = 0
        while let at = find(mark, in: shown, from: start) {
            safe += withoutRunsIn(Array(shown[start..<at]), mark) + mark
            start = at + mark.count
        }
        return safe + withoutRunsIn(Array(shown[start...]), mark)
    }

    /// Whether `standing` holds a run that a strict reading takes for a key.
    private func holdsARun(_ standing: [UInt8]) -> Bool { isStrict && withoutRunsIn(standing, []) != standing }

    /// One line of prose as it is safe to show.
    public func withheld(_ line: String) -> String { text(withheld(Array(line.utf8))) }

    /// One line as it is safe to show: a setting whose name `vouched` does
    /// not take keeps its name and loses its value.
    public func withheld(_ line: String, vouchedFor vouched: (String) -> Bool) -> String {
        text(withheld(Array(line.utf8)) { vouched(text($0)) })
    }

    /// Every line of `text`, each withheld where it carries a credential.
    public func withheld(everyLineOf text: String) -> String { self.text(everyLine(Array(text.utf8))) }

    /// At most `most` characters of `said`, each a code point, withheld
    /// before it is cut, so that a credential the cut goes through is
    /// withheld whole.
    ///
    /// Four times as many characters, and 1024 at the least, are withheld
    /// before the cut, and the cut is withheld again, which may make the
    /// excerpt longer: what reads as a sentence whole, such as `Session: a b`,
    /// can read as a credential cut short.
    ///
    /// A credential can still run past what is read: a JWT of a few
    /// kilobytes is known by the `.` after its claims, which is not read. So
    /// where `said` goes on past what is read, its last word, which that end
    /// cuts, is withheld whole wherever the excerpt reaches into it.
    public func excerpt(_ said: String, most: Int) -> String {
        let most = max(most, 0)
        let given = Array(said.utf8)
        var read = most <= Int.max / 4 ? prefix(given, max(4 * most, 1024)) : given
        if read.count < given.count { read = withoutLastWord(read) }
        return text(everyLine(prefix(everyLine(read), most)))
    }

    /// `read` with its last word, what follows its last white space, as the
    /// marker: a word cut short is read as nothing else could be.
    private func withoutLastWord(_ read: [UInt8]) -> [UInt8] {
        let space = scalars(read).last { isWhite($0.value) }
        let start = space.map { $0.at + scalar(read, $0.at).width } ?? 0
        return start < read.count ? Array(read[..<start]) + mark : read
    }

    /// `value` with anything after its question mark withheld: which
    /// parameter holds a key cannot be told.
    public func withoutQuery(_ value: String) -> String { text(withoutQuery(Array(value.utf8))) }

    /// `value` with every place a URL can carry a credential in withheld: the
    /// query, a fragment of parameters, the login in front of each host, a
    /// path segment that is a key or a JWT, and the parameters a segment may
    /// have after a `;`.
    public func withoutCredentials(_ value: String) -> String { text(withoutCredentials(Array(value.utf8))) }

    /// A path held without the address it is of, such as a request's target,
    /// with every place it can carry a credential in withheld, as
    /// ``withoutCredentials(_:)`` withholds them in the whole address.
    ///
    /// Nothing in a path says it is one: a value with no `://` in it is prose
    /// there, whose slashes part no segments. A text that opens with no `/`
    /// may be an address written without its scheme, so what stands before an
    /// `@` in it goes as a login does.
    public func pathWithoutCredentials(_ path: String) -> String { text(pathWithoutCredentials(Array(path.utf8))) }

    private func text(_ bytes: [UInt8]) -> String { String(decoding: bytes, as: UTF8.self) }

    // MARK: A line

    private func everyLine(_ text: [UInt8]) -> [UInt8] {
        Array(lines(text).map { withheld($0) }.joined(separator: [0x0A]))
    }

    private func withheld(_ line: [UInt8]) -> [UInt8] { withheld(line) { !isSecret($0) } }

    /// The separator is whichever of `:` and `=` comes first, because either
    /// can appear inside the other's value. What stands before it is a name
    /// only where it is one and what follows is a value rather than a clause;
    /// a sentence is read for the credentials inside it instead.
    private func withheld(_ given: [UInt8], _ vouched: ([UInt8]) -> Bool) -> [UInt8] {
        withoutRuns(withheldLine(given, vouched))
    }

    private func withheldLine(_ given: [UInt8], _ vouched: ([UInt8]) -> Bool) -> [UInt8] {
        // A JWT is known by its shape wherever it stands, before the line is
        // read for a name: no list vouches for one.
        let line = withoutTokens(given)
        guard let at = line.firstIndex(where: { $0 == UInt8(ascii: ":") || $0 == UInt8(ascii: "=") }) else {
            // Only a path's query can hold a key here, and a line that loses
            // none is kept with its white space.
            return words(of: line).contains { withoutAsked($0) != $0 } ? withheldWithin(line) : line
        }
        let value = Array(line[(at + 1)...])
        // A name with nothing after it opens a block, and a value an earlier
        // pass withheld has nothing left to take.
        if alreadyWithheld(value) { return line }
        let named = trimmed(Array(line[..<at]))
        var shown = Array(line[...at])
        shown.append(0x20)
        shown += mark
        if hidesTheLine(named) { return shown }
        let reads = readsAsName(named) && readsAsSetting(named, value)
        return reads && !vouched(named) ? shown : withheldWithin(line)
    }

    /// Whether `value` holds nothing left to withhold: it is the marker, left
    /// by an earlier pass, or nothing at all.
    ///
    /// It is the whole marker and never a front of it: a project words its
    /// own, and under a marker of `hidden`, `password: hid` holds a password.
    /// A marker an excerpt cut short is written whole again.
    private func alreadyWithheld(_ value: [UInt8]) -> Bool {
        let shown = trimmed(value)
        return shown.isEmpty || shown == trimmed(mark)
    }

    /// The words of `line`, where the marker is part of one word, white space
    /// and all: read word by word, a marker of several words is withheld in
    /// half, and grows on every pass.
    private func words(of line: [UInt8]) -> [[UInt8]] {
        let marker = trimmed(mark)
        var found: [[UInt8]] = []
        var start = 0
        var at = 0
        while at < line.count {
            if line[at...].starts(with: marker) {
                at += marker.count
                continue
            }
            let (value, width) = scalar(line, at)
            if isWhite(value) {
                found.append(Array(line[start..<at]))
                start = at + width
            }
            at += width
        }
        found.append(Array(line[start...]))
        return found.filter { !$0.isEmpty }
    }

    /// A line of prose, with any credential in it withheld. A line that
    /// needed nothing is answered as it came, and one that did is rebuilt
    /// from its words.
    private func withheldWithin(_ line: [UInt8]) -> [UInt8] {
        var safe: [[UInt8]] = []
        var takesNext = false
        for word in words(of: line) {
            if takesNext {
                takesNext = false
                safe.append(alreadyWithheld(word) ? word : mark)
                continue
            }
            let header = word.last == UInt8(ascii: ":") ? Array(word.dropLast()) : nil
            if let header, hidesTheLine(header) {
                safe += [word, mark]
                break
            }
            let shown = withheldWord(word)
            safe.append(shown)
            // `api_key: abc123`, where what stands in front of the colon is a
            // field's name and not a sentence's word.
            if let header, shown == word { takesNext = isSecret(header) && namesAField(header) }
        }
        let rebuilt = Array(safe.joined(separator: [0x20]))
        return find(mark, in: rebuilt) == nil ? line : rebuilt
    }

    /// One word of prose with the rules for one word applied in turn, each to
    /// what the one before it left.
    private func withheldWord(_ word: [UInt8]) -> [UInt8] {
        let held = addressed(word)
        let shown = paired(joined(held) ?? held)
        let queried = cut(shown, "?").map { $0.after.contains(UInt8(ascii: "=")) } ?? false
        return withoutAsked(withoutFragment(queried ? withoutQuery(shown) : shown))
    }

    /// One word with its query shown as far as no parameter says that it is
    /// one: of an address as a fragment of it is, and of a path, as a log
    /// writes a request, whole but for a key.
    private func withoutAsked(_ word: [UInt8]) -> [UInt8] {
        guard let (front, rest) = cut(word, "?") else { return word }
        let asked = front + Array("?".utf8)
        if find(scheme, in: front) != nil {
            let ends = rest.firstIndex(of: UInt8(ascii: "#")) ?? rest.count
            return asked + shownBehind(Array(rest[..<ends])) + Array(rest[ends...])
        }
        // A quote around a path ends its query, and a `\` past its last `/`
        // makes source of it, and no path.
        let ends = rest.firstIndex { Array("#\"\\".utf8).contains($0) } ?? rest.count
        let leaning = front.last { $0 == UInt8(ascii: "/") || $0 == UInt8(ascii: "\\") }
        guard leaning == UInt8(ascii: "/"), asksAKey(standing(Array(rest[..<ends]))) else { return word }
        return asked + mark + Array(rest[ends...])
    }

    /// Whether `query`, of a path in prose and read by what it stands for,
    /// holds a parameter whose name is secret, or is a key. A route in it is
    /// none, as prose keeps a path.
    private func asksAKey(_ query: [UInt8]) -> Bool {
        let isRoute = query.starts(with: "/".utf8) || query.starts(with: "!/".utf8)
        let pairs = query.split { $0 == UInt8(ascii: "&") || $0 == UInt8(ascii: ";") }
        return pairs.contains { joined(Array($0)) != nil } || (!isRoute && readsAsKey(query))
    }

    /// One word that is a whole setting, `api_key=abc123` or
    /// `api_key:abc123`, withheld, from the first of the first `:` and the
    /// first `=` whose name is secret.
    private func joined(_ word: [UInt8]) -> [UInt8]? {
        let separators = [UInt8(ascii: ":"), UInt8(ascii: "=")].compactMap { word.firstIndex(of: $0) }.sorted()
        guard let at = separators.first(where: { isSecret(Array(word[..<$0])) }) else { return nil }
        let value = Array(word[(at + 1)...])
        return alreadyWithheld(value) ? nil : Array(word[...at]) + mark
    }

    /// A word of pairs, `a=1&token=<token>`, with the value of every pair
    /// whose name is secret withheld.
    private func paired(_ word: [UInt8]) -> [UInt8] {
        var shown: [UInt8] = []
        var pair: [UInt8] = []
        for byte in word {
            if byte == UInt8(ascii: "&") || byte == UInt8(ascii: ";") {
                shown += joined(pair) ?? pair
                shown.append(byte)
                pair = []
            } else {
                pair.append(byte)
            }
        }
        shown += joined(pair) ?? pair
        return shown
    }

    // MARK: An address

    /// The text of a URL, whole or not, with every place it can carry a
    /// credential in withheld. What a caller holds as a URL may name its host
    /// alone, as `//host/path` does, or be a path, or be written wrongly.
    func urlWithoutCredentials(_ url: [UInt8]) -> [UInt8] {
        if hasScheme(url) { return withoutCredentials(url) }
        guard url.starts(with: Array("//".utf8)) else { return pathWithoutCredentials(url) }
        let lent = Array("https:".utf8)
        return Array(withoutCredentials(lent + url).dropFirst(lent.count))
    }

    private func withoutCredentials(_ value: [UInt8]) -> [UInt8] {
        withoutRuns(withoutFragment(withoutQuery(withinPath(addressed(value), withoutGiven))))
    }

    func pathWithoutCredentials(_ path: [UInt8]) -> [UInt8] {
        let login = loginWithoutScheme(path)
        let rest = login.map { Array(path[$0...]) } ?? path
        let shown = withoutGiven(withoutKeys(withoutLogins(rest)))
        return withoutRuns((login == nil ? [] : mark) + withoutParameters(withoutQuery(shown)))
    }

    private func withoutQuery(_ value: [UInt8]) -> [UInt8] {
        guard let (address, _) = cut(value, "?") else { return value }
        return address + Array("?".utf8) + mark
    }

    /// Only in an address, as a `#` in prose is a number or a language.
    private func withoutFragment(_ value: [UInt8]) -> [UInt8] {
        guard let (address, _) = cut(value, "#"), find(scheme, in: address) != nil else { return value }
        return withoutParameters(value)
    }

    /// What follows its `#` as `shownBehind` shows it.
    private func withoutParameters(_ value: [UInt8]) -> [UInt8] {
        guard let (address, fragment) = cut(value, "#") else { return value }
        return address + Array("#".utf8) + shownBehind(fragment)
    }

    /// What is shown of what follows the `?` or the `#` of an address: nothing
    /// of it where it holds a parameter or is a key, since `#top` is a place on
    /// a page. Where it opens as a path it is read as one: a page that is a
    /// whole application writes its routes there, as `#/reset-token/<token>` or
    /// `#!/reset-token/<token>`.
    private func shownBehind(_ behind: [UInt8]) -> [UInt8] {
        let read = standing(behind)
        if read.contains(UInt8(ascii: "=")) || readsAsKey(read) || holdsARun(read) { return mark }
        guard read.starts(with: "/".utf8) || read.starts(with: "!/".utf8) else { return behind }
        // The `!` is no segment of the path.
        let path = behind.starts(with: "!".utf8) ? 1 : 0
        return Array(behind[..<path]) + withoutKeys(Array(behind[path...]))
    }

    /// The value with its logins and the keys of its paths withheld.
    private func addressed(_ value: [UInt8]) -> [UInt8] { withinPath(withoutLogins(value), withoutKeys) }

    /// The value with the login in front of every host in it withheld,
    /// whole: a token can be the name. An address inside another's path may be
    /// percent-encoded, and so may the `@` that closes a login, so each is
    /// found in what the value stands for, and what is not withheld is kept
    /// as it is written.
    private func withoutLogins(_ value: [UInt8]) -> [UInt8] {
        let read = standing(value)
        var written = Logins(value)
        var standsFor = Logins(read)
        var shown: [UInt8] = []
        // What is shown of the value so far, and one place in it as it is
        // written and as it is read.
        var (kept, raw, stood) = (0, 0, 0)
        while let found = find(scheme, in: read, from: stood) {
            let opens = found + scheme.count
            raw = writtenAt(value, opens - stood, from: raw)
            stood = opens
            var at = written.ends(from: raw)
            if at == nil, let ends = standsFor.ends(from: stood) {
                let closes = writtenAt(value, ends - stood, from: raw)
                // Its segment is read up to the next address, whose own it is
                // not.
                let next = find(scheme, in: read, from: ends)
                let stops = next.map { writtenAt(value, $0 - ends, from: closes) } ?? value.count
                let segment = Array(value[raw..<min(stops, written.path(from: closes))])
                at = isGiven(segment, closes - raw) ? nil : closes
            }
            if let at {
                shown += value[kept..<raw]
                shown += mark
                stood += standing(Array(value[raw..<at])).count
                kept = at
                raw = at
            }
        }
        return shown + value[kept...]
    }

    /// A path, with its query and its fragment, with every segment that is a
    /// key withheld: one after a segment that names a credential, and one
    /// long and dense enough to read as a key on its own. A segment is read by
    /// what it stands for, and withheld as it is written.
    private func withoutKeys(_ path: [UInt8]) -> [UInt8] {
        var announced = Announced()
        let ends = path.firstIndex { $0 == UInt8(ascii: "?") || $0 == UInt8(ascii: "#") } ?? path.count
        let shown = eachSegment(withoutTokens(Array(path[..<ends]))) { segment in
            let (name, opener, given) = nameAndGiven(segment)
            if isPassedOver(standing(name)) { return segment }
            // What follows a credential's name is the credential, whole,
            // whatever it says, but for another name.
            if announced.isCredential, !isAKeyName(name) {
                announced = Announced()
                return withheldPiece(name) + opener + given
            }
            if announced.isSuspect, !isAKeyName(name) {
                // It goes whole, and what it says of the next is what it says
                // to every reading.
                _ = withoutPieces(name, &announced)
                announced.isSuspect = false
                return withheldPiece(name) + opener + given
            }
            return withoutPieces(name, &announced) + opener + given
        }
        return shown + path[ends...]
    }

    /// The name of a segment with each piece of it that is a key withheld: a
    /// `/` that is percent-encoded parts a name as one does a path.
    private func withoutPieces(_ name: [UInt8], _ announced: inout Announced) -> [UInt8] {
        let slashes = Array("%2F".utf8)
        let sought = raised(name)
        var shown: [UInt8] = []
        var at = 0
        while true {
            let slash = find(slashes, in: sought, from: at)
            let piece = Array(name[at..<(slash ?? name.count)])
            let read = standing(piece)
            if isPassedOver(read) {
                shown += piece
            } else {
                let isNamed = !isAKeyName(read)
                let isSure =
                    announced.isCredential && isNamed
                    || readsAsKey(
                        announced.isOwned ? beforeACommit(read) : read, afterACommitWord: announced.isCommit)
                    || withoutTokens(read) != read
                // Where only a strict reading withholds it, it says what it
                // does without that reading.
                let isKey = isSure || announced.isSuspect && isNamed || holdsARun(read)
                announced = Announced(
                    isCredential: !isSure && namesAKey(read),
                    isSuspect: isStrict && !isKey && holdsACredentialWord(read),
                    isCommit: !isSure && namesACommit(read), isOwned: !isSure)
                shown += isKey ? withheldPiece(piece) : piece
            }
            guard let slash else { return shown }
            at = slash + slashes.count
            shown += name[slash..<at]
        }
    }

    /// What stands in front of the `@` where a commit's hash follows it, as in
    /// `/actions/checkout@<hash>`, and otherwise all of it. After the name of
    /// a credential, forty hexadecimal digits are that credential, and what is
    /// in front may be one itself. It is asked of a segment behind another
    /// alone, as what none is in front of is a login as likely.
    private func beforeACommit(_ text: [UInt8]) -> [UInt8] {
        guard let at = text.lastIndex(of: UInt8(ascii: "@")), at > 0, isACommit(Array(text[(at + 1)...])) else {
            return text
        }
        let name = Array(text[..<at])
        return namesAKey(name) ? text : name
    }

    /// A piece of a path that is a credential withheld, or as it is where an
    /// earlier pass withheld it.
    private func withheldPiece(_ piece: [UInt8]) -> [UInt8] { alreadyWithheld(standing(piece)) ? piece : mark }

    /// A path, with its query and its fragment, with the parameters of each
    /// of its segments withheld. It is for a value that is a URL: in prose,
    /// what follows a `;` is as often the next pair of a connection string.
    private func withoutGiven(_ path: [UInt8]) -> [UInt8] {
        eachSegment(path) { segment in
            let (name, opener, _) = nameAndGiven(segment)
            return opener.isEmpty ? name : name + opener + mark
        }
    }

    /// `text` with each JWT in it as the marker.
    func withoutTokens(_ text: [UInt8]) -> [UInt8] {
        var shown: [UInt8] = []
        var at = 0
        while let found = tokenIn(text, from: at) {
            shown += text[at..<found.lowerBound]
            shown += mark
            at = found.upperBound
        }
        shown += text[at...]
        return shown
    }
}

/// How many letters and digits a strict reading takes for a key.
private let shortestRun = 20

/// `text` with each run of letters and digits that holds both as `marker`.
private func withoutRunsIn(_ text: [UInt8], _ marker: [UInt8]) -> [UInt8] {
    var shown: [UInt8] = []
    var start = 0
    for at in 0...text.count {
        if at < text.count, isASCIIAlphanumeric(text[at]) { continue }
        let run = text[start..<at]
        let isKey = run.count >= shortestRun && run.contains(where: isDigit) && !run.allSatisfy(isDigit)
        shown += isKey ? marker : Array(run)
        if at < text.count { shown.append(text[at]) }
        start = at + 1
    }
    return shown
}

/// What a segment of a path says of the next one.
private struct Announced {
    /// That it is a credential.
    var isCredential = false
    /// That a strict reading takes it for one, which is kept apart: what the
    /// rules withhold without that reading, they withhold with it.
    var isSuspect = false
    /// That forty hexadecimal digits in it are a commit's hash.
    var isCommit = false
    /// That it stands behind another that is shown, as a name behind its
    /// owner's does.
    var isOwned = false
}

/// Whether a segment is none, as an empty one is and one a client takes out,
/// and stands between a name and its credential.
private func isPassedOver(_ segment: [UInt8]) -> Bool {
    segment.isEmpty || segment == Array(".".utf8) || segment == Array("..".utf8)
}

// MARK: A token

/// How every token's header, and a signed token's payload, opens.
private let opening = Array("eyJ".utf8)

/// The fewest characters a token's header is written in.
private let shortestHeader = 14

/// The most words, each closed by `_` or `-`, a token may be glued behind:
/// the `{0,3}` of `Withholder.jwt`.
private let mostGlued = 3

/// Whether base64url writes a byte.
private func isWritten(_ byte: UInt8) -> Bool {
    isASCIIAlphanumeric(byte) || byte == UInt8(ascii: "-") || byte == UInt8(ascii: "_")
}

/// Where the run of characters base64url writes from `at` ends.
private func run(_ text: [UInt8], _ at: Int) -> Int { text[at...].firstIndex { !isWritten($0) } ?? text.count }

private func isDot(_ text: [UInt8], _ at: Int) -> Bool { at < text.count && text[at] == UInt8(ascii: ".") }

/// Whether a token may begin at `at`: at the start, after a character
/// base64url does not write, after an escape whose last characters are its
/// own, or behind a name glued to it.
private func begins(_ text: [UInt8], _ at: Int) -> Bool {
    guard at > 0, isWritten(text[at - 1]) else { return true }
    let last = text[at - 1]
    if last == UInt8(ascii: "_") || last == UInt8(ascii: "-") { return glued(text, at) }
    let escaped = at >= 2 && text[at - 2] == UInt8(ascii: "\\") && Array("nrt".utf8).contains(last)
    let encoded = at >= 3 && text[at - 3] == UInt8(ascii: "%") && isHex(text[at - 2]) && isHex(last)
    let jsonEscaped =
        at >= 6 && text[at - 6] == UInt8(ascii: "\\") && text[at - 5] == UInt8(ascii: "u")
        && text[(at - 4)..<at].allSatisfy(isHex)
    return escaped || encoded || jsonEscaped
}

/// Whether what is glued in front of a token at `at`, back to where its run
/// of base64url begins, is no more than `mostGlued` words, each closed by `_`
/// or `-`. It looks no further back than the word past them.
private func glued(_ text: [UInt8], _ at: Int) -> Bool {
    var joints = 0
    var back = at - 1
    while back >= 0, isWritten(text[back]) {
        if text[back] == UInt8(ascii: "_") || text[back] == UInt8(ascii: "-") {
            joints += 1
            if joints > mostGlued { return false }
        }
        back -= 1
    }
    return true
}

/// Where the first JWT in `text` from `from` on is: a header, and then the
/// four parts of an encrypted token or the payload and signature of a signed
/// one. Where a start that may begin one is no token, no later start in its
/// run is either, as each reads to where the run ends: the run is passed
/// over, and read once.
private func tokenIn(_ text: [UInt8], from: Int) -> Range<Int>? {
    var from = from
    while let at = find(opening, in: text, from: from) {
        guard begins(text, at) else {
            from = at + opening.count
            continue
        }
        let header = run(text, at)
        if header - at >= shortestHeader, isDot(text, header),
            let end = encrypted(text, header + 1) ?? signed(text, header + 1)
        {
            return at..<end
        }
        from = header
    }
    return nil
}

/// Where an encrypted token's tag ends, from its encrypted key at `at`, empty
/// or not, then three parts that are not empty.
private func encrypted(_ text: [UInt8], _ at: Int) -> Int? {
    var end = run(text, at)
    for _ in 0..<3 {
        guard isDot(text, end) else { return nil }
        let part = run(text, end + 1)
        guard part > end + 1 else { return nil }
        end = part
    }
    return end
}

/// Where a signed token's signature ends, from a payload at `at` that starts
/// `eyJ`, a dot and a signature, empty or not.
private func signed(_ text: [UInt8], _ at: Int) -> Int? {
    guard text[at...].starts(with: opening) else { return nil }
    let end = run(text, at)
    return isDot(text, end) ? run(text, end + 1) : nil
}

/// An address that carries a login in front of its host, such as
/// `postgres://app:hunter2@db/app`, shown with its login withheld,
/// `postgres://[REDACTED]@db/app`.
public struct Login: Sendable, Equatable, Redacting {
    /// What stands before `://`.
    public let scheme: String
    /// The login, up to its closing `@`.
    public let login: Secret
    /// The rest of the address, from that `@` on.
    public let rest: String

    /// The login in front of the host of `address`, `nil` where it carries
    /// none. It is read out of the authority alone, so an `@` in a path or a
    /// query is not mistaken for one, and at the last `@` in it, which is the
    /// one every client splits on.
    public init?(in address: String) {
        guard let (before, after) = cut(Array(address.utf8), "://"), let at = Logins.end(after) else { return nil }
        self.scheme = String(decoding: before, as: UTF8.self)
        self.login = Secret(String(decoding: after[..<at], as: UTF8.self))
        self.rest = String(decoding: after[at...], as: UTF8.self)
    }

    public var description: String { "\(scheme)://\(login)\(rest)" }
}
