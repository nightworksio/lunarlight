import Lunarlight

// The headers that carry a credential, and how the value of one is shown, as
// the Rust crate `lunarlight-http` shows it. A caller may give an
// `Authorization` as plain text, and by its header's name it is known for a
// credential. What says how it is sent, such as `Bearer `, stays.

/// The headers whose value is a credential.
let credentialHeaders: Set<String> = [
    "api-key", "apikey", "authorization", "cookie", "private-token", "proxy-authorization", "set-cookie",
    "x-access-token", "x-amz-security-token", "x-api-key", "x-auth-token", "x-goog-api-key", "x-vault-token",
]

/// The headers that carry a credential, which no word of their name says.
let namedHeaders: Set<String> = ["openticket-identifier"]

/// Words of a header's name that say its value is a credential, beside those
/// that name one anywhere, `token` and `key` among them.
let credentialHeaderWords = ["assertion", "auth", "cookie", "jwt", "otp", "session", "sessionid", "ticket"]

/// Words of a header's name that say its value is a number, a time or a choice
/// about the credential named in front of them, as in `X-Token-Expires`. In
/// front of its name they say nothing: the value of `X-Reset-Token` is a
/// token.
let openWords = ["algorithm", "allow", "count", "expires", "limit", "ratelimit", "remaining", "reset", "used"]

/// The schemes an `Authorization` is written in. What stands first in one of
/// another scheme may be the credential itself, so nothing of it is shown.
let authorizationSchemes = [
    "ApiKey", "AWS", "AWS4-HMAC-SHA256", "Basic", "Bearer", "Bot", "Concealed", "Digest", "DPoP", "GenieKey", "GNAP",
    "GoogleLogin", "Hawk", "HMAC", "HOBA", "Key", "Klaviyo-API-Key", "MAC", "Mutual", "Negotiate", "NTLM", "OAuth",
    "PrivateToken", "SCRAM-SHA-1", "SCRAM-SHA-256", "SharedAccessSignature", "SharedKey", "SharedKeyLite",
    "Signature", "Splunk", "SSWS", "Token", "vapid", "Zoho-oauthtoken",
]

/// What a sub-protocol announces a credential by, beside a credential's name.
let protocolNames = ["auth", "authorization", "jwt", "session", "ticket"]

/// The keys that open nothing, as a header's name writes them: the name of a
/// request, of what a cache holds, of a handshake's nonce, and a key that is
/// published, and the choice about credentials of a request across origins.
let openKeys = [
    "access-control-allow-credentials", "cache-key", "idempotency-key", "public-key", "sec-web-socket-key",
    "sec-websocket-key", "surrogate-key",
]

/// The headers whose value is a URL, beside those the last word tells.
let addressHeaders: Set<String> = ["azure-asyncoperation", "destination", "origin", "referer", "sourcemap"]

/// The last word of a header's name that says its value is a URL or a path, as
/// `X-Original-URL` does.
let addressLastWords = ["location", "path", "redirect", "uri", "url"]

/// The longest name a marker has, in code points: what follows the front of
/// one and does not end within them is text.
let longestMarkerName = 128

private let schemes = Set(authorizationSchemes.map { raised(Array($0.utf8)) })
private let announcing = Set(protocolNames.map { raised(Array($0.utf8)) })
private let redacted = Array(Secret.redacted.utf8)
private let equals = UInt8(ascii: "=")
private let semicolon = UInt8(ascii: ";")

/// The values of headers as they are shown, read one after another: the lines
/// of a `Sec-WebSocket-Protocol` are one list, and a credential may stand in
/// another line than its name.
struct ShownHeaders {
    /// Whether the last sub-protocol names a credential, which the next is.
    private var afterAName = false

    /// The value of the header `name` as it is shown: each secret in it by its
    /// redaction, and what was given as plain text withheld where the name
    /// says it is a credential. A URL in one, such as in `Location`, `Link` or
    /// `Refresh`, is shown as a URL is, and what does not read as one is
    /// withheld.
    mutating func value(of name: String, _ value: SecretText) -> String {
        let spelled = spelled(name)
        let bare = Array(value.redacted { _ in Secret.redacted }.utf8)
        let shown: [UInt8]
        if addressHeaders.contains(spelled) || addressLastWords.contains(nameWords(name).last ?? "") {
            shown = address(bare)
        } else if spelled == "link" {
            shown = Links(bare).shown() ?? redacted
        } else if spelled == "refresh" {
            shown = refresh(bare)
        } else if spelled == "sec-websocket-protocol" {
            shown = protocols(bare)
        } else if authorizes(nameWords(name)) {
            shown = authorization(Array(value.description.utf8))
        } else if withholdsValue(ofHeader: name) {
            shown = masked(name, Array(value.description.utf8))
        } else {
            shown = isURL(bare) ? address(bare) : bare
            if shown == bare { return value.description }
        }
        return String(decoding: shown, as: UTF8.self)
    }

    /// The value of a `Sec-WebSocket-Protocol`, a list, with each shown in its
    /// place.
    private mutating func protocols(_ value: [UInt8]) -> [UInt8] {
        var shown: [[UInt8]] = []
        for element in value.split(separator: UInt8(ascii: ","), omittingEmptySubsequences: false) {
            let start = element.firstIndex { !isBlank($0) } ?? element.endIndex
            let end = element.lastIndex { !isBlank($0) }.map { $0 + 1 } ?? element.endIndex
            shown.append(Array(element[..<start]) + offered(Array(element[start..<end])) + Array(element[end...]))
        }
        return Array(shown.joined(separator: Array(",".utf8)))
    }

    /// The next sub-protocol as it is shown. Some services take a credential
    /// as one, since a browser sends no header of its own: after a name that
    /// says so, `api-key.<key>`, `token-<token>` or `access_token, <token>`,
    /// or as it is. An empty one is none, and stands between a name and its
    /// credential.
    private mutating func offered(_ name: [UInt8]) -> [UInt8] {
        if name.isEmpty { return name }
        let after = afterAName
        afterAName = false
        if after, !isAName(name) { return redacted }
        if let held = heldAfterAName(name) {
            // A name at its end may still announce the next.
            let last = cutAt(name, ".:=_-").last ?? []
            afterAName = announces(last)
            // What stands in front may hold a key of its own.
            let front = Array(name[..<held])
            return isKey(front) ? redacted : front + redacted
        }
        if isKey(name) { return redacted }
        afterAName = announces(name)
        return name
    }
}

/// The parts of `text` between any of the bytes of `signs`, each of them, the
/// empty ones too.
private func cutAt(_ text: [UInt8], _ signs: String) -> [[UInt8]] {
    let signs = Array(signs.utf8)
    return text.split(omittingEmptySubsequences: false, whereSeparator: { signs.contains($0) }).map { Array($0) }
}

/// Where in a sub-protocol the credential begins that a part of it announces,
/// or nothing where none does, or where it announces the next one. Its parts
/// stand between a `.`, a `:` and a `=`, and a word of a part between a `-` and
/// a `_`: `api-key.<key>` and `token-<token>`, while `openai-api-key` and
/// `session-refresh-token` are names to their end.
private func heldAfterAName(_ name: [UInt8]) -> Int? {
    var starts = 0
    for part in cutAt(name, ".:=") {
        let ends = starts + part.count
        let words = cutAt(part, "-_")
        if let names = words.firstIndex(where: announces) {
            let more = Array(words[(names + 1)...])
            if more.isEmpty || goesOnAsAName(more) { return ends < name.count ? ends + 1 : nil }
            // Each word up to it, with the sign after it.
            return starts + words[...names].map { $0.count + 1 }.reduce(0, +)
        }
        starts = ends + 1
    }
    return nil
}

/// Whether `more`, the words joined to one that announces a credential, are a
/// part of its name: such names, of which the last may be of several words.
private func goesOnAsAName(_ more: [[UInt8]]) -> Bool {
    let other = more.firstIndex { !isAName($0) } ?? more.count - 1
    return isAName(Array(more[other...].joined(separator: Array("-".utf8))))
}

/// Whether a word of `text` says that a credential follows.
private func announces(_ text: [UInt8]) -> Bool {
    namesAKey(text)
        || raised(text).split { !isASCIIAlphanumeric($0) }.contains { announcing.contains(Array($0)) }
}

/// Whether `text` is, whole, what announces a credential.
private func isAName(_ text: [UInt8]) -> Bool { isAKeyName(text) || announcing.contains(raised(text)) }

/// The value of an `Authorization` with its credential withheld, and all of it
/// where it opens with none of the schemes. A marker that stands there stays.
private func authorization(_ value: [UInt8]) -> [UInt8] {
    if let space = value.firstIndex(of: 0x20), schemes.contains(raised(Array(value[..<space]))) {
        return masked("authorization", value)
    }
    return value.isEmpty || isMarker(value) ? value : redacted
}

/// Whether `value` is, whole, a URL, or a path with a query.
private func isURL(_ value: [UInt8]) -> Bool {
    (hasScheme(value) || value.first == UInt8(ascii: "/") && value.contains(UInt8(ascii: "?")))
        && !scalars(value).contains { isWhite($0.value) }
}

/// Whether `text`, of no `/`, reads as a key.
private func isKey(_ text: [UInt8]) -> Bool {
    // It is read as a path of one segment: behind a slash.
    let path = [0x2F] + text
    return Withholder.standard.pathWithoutCredentials(path) != path
}

/// The white space of a header's grammar.
private func isBlank(_ byte: UInt8) -> Bool { byte == 0x20 || byte == 0x09 }

/// The words of a header's name as the lists write them, cut where a capital
/// begins a word too: `X-SessionId` is `x-session-id`, and `X-OAuth-Scopes`
/// holds no `auth`.
private func nameWords(_ name: String) -> [String] {
    spelledApart(name).split(separator: "-", omittingEmptySubsequences: false).map { String($0) }
}

/// `name` as the lists write one, with a `-` in front of each capital that
/// follows a small letter or a digit.
private func spelledApart(_ name: String) -> String {
    var apart: [UInt8] = []
    for byte in name.utf8 {
        if isCapital(byte), let last = apart.last, isSmall(last) || isDigit(last) { apart.append(UInt8(ascii: "-")) }
        apart.append(byte)
    }
    return spelled(String(decoding: apart, as: UTF8.self))
}

/// Whether a header with these words in its name is an `Authorization`,
/// whoever hands it on.
private func authorizes(_ words: [String]) -> Bool {
    words.contains("authorization") || words.contains("authorizations")
}

/// `name` as the lists write one: in lower case, and with `-` for `_`.
private func spelled(_ name: String) -> String {
    let written = trimmed(Array(name.utf8)).map { $0 == UInt8(ascii: "_") ? UInt8(ascii: "-") : lowered($0) }
    return String(decoding: written, as: UTF8.self)
}

private func lowered(_ byte: UInt8) -> UInt8 { isCapital(byte) ? byte + 0x20 : byte }

/// Whether what shows the header `name` withholds its value: it is one of the
/// lists, or a word of its name says so, whole, as a path's segment says it or
/// as one of ``credentialHeaderWords`` does: each vendor names its own. The
/// few keys that open nothing are ``openKeys``, and so is what one of
/// ``openWords`` after the last such word says is no credential, and a number
/// of `tokens` that a limit of a rate counts.
func withholdsValue(ofHeader name: String) -> Bool {
    let whole = spelled(name)
    if credentialHeaders.contains(whole) || namedHeaders.contains(whole) || authorizes(nameWords(name)) { return true }
    var own = Array(spelledApart(name).utf8)
    let isRate = ["ratelimit", "rate-limit"].contains { find(Array($0.utf8), in: own) != nil }
    for open in openKeys { own = replaced(own, Array(open.utf8), with: []) }
    let words = own.split(separator: UInt8(ascii: "-")).map { Array($0) }
    let says = words.lastIndex { word in
        let one = word.last == UInt8(ascii: "s") ? Array(word.dropLast()) : word
        return !(isRate && word == Array("tokens".utf8))
            && (namesAKey(word) || credentialHeaderWords.contains(String(decoding: one, as: UTF8.self)))
    }
    return says.map { says in
        !words[says...].contains { openWords.contains(String(decoding: $0, as: UTF8.self)) }
    } ?? false
}

extension Array where Element == UInt8 {
    /// The bytes without those at the start that are white space in ASCII, as
    /// the HTML standard has it.
    fileprivate func pastWhite() -> [UInt8] { Array(drop { [0x09, 0x0A, 0x0C, 0x0D, 0x20].contains($0) }) }

    /// The bytes up to and with the first `sign`, none where there is none,
    /// and the rest.
    fileprivate func parted(after sign: UInt8) -> (before: [UInt8], after: [UInt8]) {
        let at = firstIndex(of: sign).map { $0 + 1 } ?? startIndex
        return (Array(self[..<at]), Array(self[at...]))
    }
}

// MARK: A credential

/// Whether `text` is what a secret is shown as, named or not, and nothing
/// else.
private func isMarker(_ text: [UInt8]) -> Bool {
    if text == redacted { return true }
    let front = Array(redacted.dropLast()) + [UInt8(ascii: ":")]
    guard text.starts(with: front), text.last == UInt8(ascii: "]"), text.count > front.count + 1 else { return false }
    let name = scalars(Array(text[front.count..<(text.count - 1)]))
    return name.count <= longestMarkerName && !name.contains { $0.value == 0x5D || isWhite($0.value) }
}

/// The value of a header that carries a credential with a marker in place of
/// it: the scheme in front of one stays, and so do a cookie's name and what
/// follows its value.
private func masked(_ name: String, _ value: [UInt8]) -> [UInt8] {
    func hidden(_ held: [UInt8]) -> [UInt8] { held.isEmpty || isMarker(held) ? held : redacted }
    func cookie(_ pair: [UInt8]) -> [UInt8] {
        let (name, held) = pair.parted(after: equals)
        return name + hidden(held)
    }
    switch String(decoding: name.utf8.map(lowered), as: UTF8.self) {
    case "authorization", "proxy-authorization":
        let (scheme, held) = value.parted(after: UInt8(ascii: " "))
        return scheme + hidden(held)
    case "set-cookie":
        let ends = value.firstIndex(of: semicolon) ?? value.count
        return cookie(Array(value[..<ends])) + value[ends...]
    case "cookie":
        let cookies = value.split(separator: semicolon, omittingEmptySubsequences: false)
        return Array(cookies.map { cookie(Array($0)) }.joined(separator: [semicolon]))
    default: return hidden(value)
    }
}

// MARK: A URL

/// A URL, in which every secret is a marker, as one is shown. One with white
/// space within it is no URL, and what it holds is withheld.
private func address(_ url: [UInt8]) -> [UInt8] {
    if scalars(trimmed(url)).contains(where: { isWhite($0.value) }) { return redacted }
    return Withholder.standard.urlWithoutCredentials(url)
}

/// The value of a `Link`, read by RFC 8288 from its start on.
private struct Links {
    private let value: [UInt8]
    private var at = 0

    init(_ value: [UInt8]) { self.value = value }

    /// The value with the target of each link and each parameter that holds a
    /// URL shown as a URL is, or nothing where it is no list of links: where a
    /// credential stands is not told then.
    func shown() -> [UInt8]? {
        var reader = self
        return reader.read()
    }

    private mutating func read() -> [UInt8]? {
        var shown: [UInt8] = []
        while true {
            // An empty element of a list is passed over.
            shown += taken { isBlank($0) || $0 == UInt8(ascii: ",") }
            if at == value.count { return shown }
            guard takes(UInt8(ascii: "<")) else { return nil }
            let target = taken { $0 != UInt8(ascii: ">") }
            guard takes(UInt8(ascii: ">")) else { return nil }
            shown += Array("<".utf8) + address(target) + Array(">".utf8)
            while true {
                shown += taken(isBlank)
                if at == value.count || value[at] == UInt8(ascii: ",") { break }
                guard takes(semicolon) else { return nil }
                shown.append(semicolon)
                shown += taken(isBlank)
                guard let next = parameter() else { return nil }
                shown += next
            }
        }
    }

    /// The next parameter, with its value as it is shown.
    private mutating func parameter() -> [UInt8]? {
        let name = taken(isTokenCharacter)
        var shown = name + taken(isBlank)
        guard takes(equals) else {
            let isEnded = at == value.count || value[at] == semicolon || value[at] == UInt8(ascii: ",")
            return !name.isEmpty || isEnded ? shown : nil
        }
        if name.isEmpty { return nil }
        shown.append(equals)
        shown += taken(isBlank)
        let quote = UInt8(ascii: "\"")
        guard takes(quote) else {
            let held = taken { !isBlank($0) && $0 != semicolon && $0 != UInt8(ascii: ",") && $0 != quote }
            return shown + parameterValue(name, held)
        }
        guard let closes = closing() else { return nil }
        let held = Array(value[at..<closes])
        at = closes + 1
        return shown + [quote] + parameterValue(name, held) + [quote]
    }

    /// Where the quote is that closes the text from here on: the first that no
    /// backslash stands in front of.
    private func closing() -> Int? {
        var next = at
        while next < value.count {
            if value[next] == UInt8(ascii: "\"") { return next }
            // What stands after a backslash closes nothing.
            next += value[next] == UInt8(ascii: "\\") ? 2 : 1
        }
        return nil
    }

    /// The bytes from here on that `isWanted` takes, which are passed.
    private mutating func taken(_ isWanted: (UInt8) -> Bool) -> [UInt8] {
        let ends = value[at...].firstIndex { !isWanted($0) } ?? value.count
        defer { at = ends }
        return Array(value[at..<ends])
    }

    /// Whether `sign` stands here, which is passed.
    private mutating func takes(_ sign: UInt8) -> Bool {
        guard at < value.count, value[at] == sign else { return false }
        at += 1
        return true
    }
}

/// Whether a byte may stand in the name of a parameter.
private func isTokenCharacter(_ byte: UInt8) -> Bool {
    isASCIIAlphanumeric(byte) || Array("!#$%&'*+.^_`|~-".utf8).contains(byte)
}

/// The value of a link's parameter `name` as it is shown: `anchor` is a URL,
/// and so may each word of another be. One whose name says it is a credential
/// is withheld, and so is one written with escapes, by a backslash or as RFC
/// 8187 has it after a `*`, where it would lose something written without
/// them.
private func parameterValue(_ name: [UInt8], _ held: [UInt8]) -> [UInt8] {
    if namesAKey(name) { return redacted }
    let isExtended = name.last == UInt8(ascii: "*")
    let isAnchor = raised(isExtended ? Array(name.dropLast()) : name) == Array("ANCHOR".utf8)
    let shown = { (text: [UInt8]) -> [UInt8] in
        if isAnchor { return address(text) }
        let words = text.split(separator: 0x20, omittingEmptySubsequences: false).map { shownWord(Array($0)) }
        return Array(words.joined(separator: [0x20]))
    }
    let backslash = UInt8(ascii: "\\")
    if !isExtended, !held.contains(backslash) { return shown(held) }
    guard let read = isExtended ? percentDecoded(held) : held.filter({ $0 != backslash }), shown(read) == read else {
        return redacted
    }
    return held
}

/// A word of a text, as a URL is shown where it is one: it holds a `://`, or a
/// query with a parameter in it.
private func shownWord(_ word: [UInt8]) -> [UInt8] {
    let isAsked = cut(word, "?")?.after.contains(equals) ?? false
    return isAsked || find(scheme, in: word) != nil ? address(word) : word
}

/// The text `text` stands for, every byte of it, or nothing where an escape in
/// it is none, or what it stands for is no UTF-8.
private func percentDecoded(_ text: [UInt8]) -> [UInt8]? {
    var read: [UInt8] = []
    var at = 0
    while at < text.count {
        if text[at] != UInt8(ascii: "%") {
            read.append(text[at])
            at += 1
            continue
        }
        guard at + 2 < text.count, let byte = escapedByte(text, at) else { return nil }
        read.append(byte)
        at += 3
    }
    return String(decoding: read, as: UTF8.self).utf8.elementsEqual(read) ? read : nil
}

/// The value of a `Refresh` with the URL after its time shown as a URL is, by
/// the steps the HTML standard reads one in: a time, a `;`, a `,` or white
/// space, and the URL, after `url=` or not and in quotes or not. What follows
/// the closing quote is read by nobody and withheld. A value that is none is
/// shown as a URL whole.
private func refresh(_ value: [UInt8]) -> [UInt8] {
    guard let rest = afterTime(value) else { return address(value) }
    let url = namedURL(rest) ?? rest
    var shown = Array(value.dropLast(url.count))
    guard let quote = url.first, quote == UInt8(ascii: "\"") || quote == UInt8(ascii: "'") else {
        return shown + address(url)
    }
    shown.append(quote)
    let quoted = Array(url.dropFirst())
    guard let closes = quoted.firstIndex(of: quote) else { return shown + address(quoted) }
    shown += address(Array(quoted[..<closes]))
    shown.append(quote)
    let after = Array(quoted[(closes + 1)...])
    return shown + (trimmed(after).isEmpty ? after : redacted)
}

/// What follows the time of a `Refresh` and what parts the two, or nothing
/// where it opens with no time or nothing parts them.
private func afterTime(_ value: [UInt8]) -> [UInt8]? {
    let time = value.pastWhite()
    let rest = Array(time.drop { isDigit($0) || $0 == UInt8(ascii: ".") })
    var url = rest.pastWhite()
    if url.first == semicolon || url.first == UInt8(ascii: ",") { url.removeFirst() }
    return time.count != rest.count && url.count != rest.count ? url.pastWhite() : nil
}

/// What follows the `url=` that `text` opens with, in any case and with white
/// space around its `=`.
private func namedURL(_ text: [UInt8]) -> [UInt8]? {
    guard raised(Array(text.prefix(3))) == Array("URL".utf8) else { return nil }
    let rest = Array(text.dropFirst(3)).pastWhite()
    return rest.first == equals ? Array(rest.dropFirst()).pastWhite() : nil
}
