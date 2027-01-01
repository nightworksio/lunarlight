import Lunarlight

extension Secret {
    /// The words that name a credential itself: a setting called by one is
    /// secret, and a path segment after one is the credential it names.
    public static let credentialWords = ["KEY", "PASS", "SECRET", "TOKEN", "PRIVATE", "CREDENTIAL", "BEARER"]

    /// The words that name the account or the sign-in a credential belongs
    /// to: a setting called by one is secret too. A path segment after one is
    /// not withheld, because a path names accounts by their routes.
    public static let accountWords = ["AUTH", "USER", "SESSION", "COOKIE"]

    /// The names that are a credential only as a whole word, being too short
    /// to look for inside a longer one: `SID` is a session cookie, and
    /// `INSIDE` is not one.
    public static let wholeWords = ["SID", "PHPSESSID"]

    /// The headers whose whole value is a credential, whatever it is written
    /// in.
    public static let headers = ["AUTHORIZATION", "PROXY-AUTHORIZATION", "COOKIE", "SET-COOKIE"]

    /// Whether the value of the setting `name` must be withheld when
    /// configuration is shown: the name holds one of the credential or the
    /// account words anywhere, read without its `_`, `-` and spaces, or one
    /// of the whole words as a word of its own, in any ASCII case.
    public static func isNamed(by name: String) -> Bool { isSecret(Array(name.utf8)) }
}

private let credentials = Secret.credentialWords.map { Array($0.utf8) }
private let accounts = Secret.accountWords.map { Array($0.utf8) }
private let wholes = Secret.wholeWords.map { Array($0.utf8) }
private let hidden = Secret.headers.map { Array($0.utf8) }

/// Whether `text` holds any of `wanted`.
private func holdsAny(_ text: [UInt8], _ wanted: [[UInt8]]) -> Bool {
    wanted.contains { find($0, in: text) != nil }
}

/// `raised`, a name in capitals, without what joins its words.
private func unjoined(_ raised: [UInt8]) -> [UInt8] {
    raised.filter { $0 != UInt8(ascii: "_") && $0 != UInt8(ascii: "-") && $0 != UInt8(ascii: " ") }
}

/// Whether a path segment holds one of the words that name a credential
/// anywhere.
func holdsACredentialWord(_ segment: [UInt8]) -> Bool { holdsAny(unjoined(raised(segment)), credentials) }

func isSecret(_ name: [UInt8]) -> Bool {
    let upper = raised(name)
    let joined = unjoined(upper)
    if holdsAny(joined, credentials) || holdsAny(joined, accounts) { return true }
    return upper.split(whereSeparator: { !isASCIIAlphanumeric($0) }).contains { word in
        wholes.contains { $0.elementsEqual(word) }
    }
}

/// Whether a name is a header whose whole value is a credential.
func hidesTheLine(_ name: [UInt8]) -> Bool { hidden.contains(raised(name)) }

/// Words that name a credential where a path segment holds one whole, beside
/// the credential words and what the name of a credential ends with.
let segmentNames = ["PASSCODE", "PASSKEY"]

/// What the name of a credential ends with, whatever it is for: `DB_PASSWORD`,
/// `githubToken`, `RAILS_MASTER_KEY`. An ending and not a word within, so that
/// `max_tokens` is none.
let credentialEndings = [
    "_password", "_passwd", "_pwd", "_wachtwoord", "_passphrase", "_secret", "_token", "_api_key", "_access_key",
    "_auth_key", "_private_key", "_secret_key", "_signing_key", "_session_id", "_encryption_key", "_master_key",
    "_hmac_key", "_license_key",
]

/// The names of a credential, whole: after a path's segment that names a
/// credential, what is one of these is a name too, and anything else is the
/// credential, though it ends in such a word.
let keyNames = [
    "access_key", "access_token", "api_key", "api_token", "auth_key", "auth_token", "bearer", "bearer_token",
    "client_key", "client_secret", "credential", "csrf_token", "device_token", "id_token", "key", "pass", "passcode",
    "passkey", "passphrase", "passwd", "password", "personal_access_token", "private", "private_key", "pwd",
    "refresh_token", "secret", "secret_key", "session_token", "signing_key", "token", "wachtwoord", "webhook_secret",
]

/// The path segments after which forty hexadecimal digits are a commit's hash.
/// Anywhere else they are as likely a token, which several code hosts write
/// so.
let commitWords = [
    "archive", "blame", "blob", "blobs", "check-runs", "commit", "commits", "compare", "diff", "patch", "raw", "rev",
    "revision", "revisions", "statuses", "tree", "trees",
]

private let plainNames = Set(keyNames.map { plain(Array($0.utf8)) })
private let plainCommits = Set(commitWords.map { raised(Array($0.utf8)) })
private let segmentCredentials = credentials + segmentNames.map { Array($0.utf8) }

/// The endings as a name is compared with them, in capitals.
private let credentialEnds = credentialEndings.map { plain(Array($0.utf8)) }

/// A name without its `_`, `-` and spaces, in capitals.
func plain(_ name: [UInt8]) -> [UInt8] {
    raised(name.filter { $0 != UInt8(ascii: "_") && $0 != UInt8(ascii: "-") && $0 != UInt8(ascii: " ") })
}

private func ends(_ name: [UInt8], with ending: [UInt8]) -> Bool { name.suffix(ending.count).elementsEqual(ending) }

/// Whether `word`, in capitals, is a credential's name or ends with one, or
/// is several of them, with an `S` after it.
private func isCredential(_ word: [UInt8]) -> Bool {
    let isOne = { (word: [UInt8]) in
        segmentCredentials.contains(word) || credentialEnds.contains { ends(word, with: $0) }
    }
    return isOne(word) || word.last == UInt8(ascii: "S") && isOne(Array(word.dropLast()))
}

/// Whether a path segment names a credential, so the one after it is that
/// credential: one of its words does, whole. `/keys/` and `/accessTokens/`
/// do, while `/keyboard/` and `/monkey/` only hold the letters.
func namesAKey(_ segment: [UInt8]) -> Bool { segmentWords(segment).contains { isCredential(raised($0)) } }

/// Whether `text` is, whole, the name of a credential, `access_token` or
/// `API-Keys`, and not a text that holds such a word or ends in one: after a
/// name, `my-secret-9f2` and `hunter2token` are the credential the name
/// announced. A route's placeholder, `{key}`, is a name too.
func isAKeyName(_ text: [UInt8]) -> Bool {
    let isPlaceholder = text.count > 1 && text.first == UInt8(ascii: "{") && text.last == UInt8(ascii: "}")
    let name = plain(isPlaceholder ? Array(text.dropFirst().dropLast()) : text)
    return plainNames.contains(name) || name.last == UInt8(ascii: "S") && plainNames.contains(Array(name.dropLast()))
}

/// Whether forty hexadecimal digits after `segment` are a commit's hash.
func namesACommit(_ segment: [UInt8]) -> Bool { plainCommits.contains(raised(segment)) }

/// The words of a path segment, each written in one case or with a capital
/// first, between digits, separators and changes of case. A letter past ASCII
/// is part of one, and has no case here.
func segmentWords(_ segment: [UInt8]) -> [[UInt8]] {
    let isLower = { (byte: UInt8) in isSmall(byte) || byte >= 0x80 }
    var words: [[UInt8]] = []
    var word: [UInt8] = []
    for byte in segment {
        if isCapital(byte), let last = word.last, isLower(last) {
            words.append(word)
            word = []
        }
        if isLower(byte), word.count > 1, let last = word.last, isCapital(last) {
            // Of several capitals in front of small letters, the last one
            // opens the next word.
            words.append(Array(word.dropLast()))
            word = [last]
        }
        if isCapital(byte) || isLower(byte) {
            word.append(byte)
        } else if !word.isEmpty {
            words.append(word)
            word = []
        }
    }
    return word.isEmpty ? words : words + [word]
}

/// Whether a run of text is written the way a setting is named: one word, of
/// the characters names are built from.
func readsAsName(_ text: [UInt8]) -> Bool {
    !text.isEmpty
        && scalars(text).allSatisfy { isAlphanumeric($0.value) || [0x5F, 0x2D, 0x2E].contains($0.value) }
}

/// Whether a word reads as the name of a field rather than as a word in a
/// sentence: it carries a separator, it shouts, or it changes case within
/// itself. The marker words are ordinary English, and a clause that ends on
/// one keeps its sentence.
func namesAField(_ word: [UInt8]) -> Bool {
    scalars(word).contains { at, value in !isAlphabetic(value) || at > 0 && !isLowercase(value) }
}

/// Whether a name and what follows it read as a setting rather than as the
/// front of a sentence. A credential's name, whole and in small letters, is
/// one whatever follows it: `password: correct horse battery` is a
/// passphrase, and nobody opens a sentence with a small letter.
func readsAsSetting(_ name: [UInt8], _ value: [UInt8]) -> Bool {
    namesAField(name) || words(value).count == 1 || isASmallKeyName(name)
}

/// Whether `name` is, whole, a credential's name and opens with a small
/// letter.
private func isASmallKeyName(_ name: [UInt8]) -> Bool {
    !name.isEmpty && isLowercase(scalar(name, 0).value) && isAKeyName(name)
}
