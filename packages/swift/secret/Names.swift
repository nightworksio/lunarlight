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

func isSecret(_ name: [UInt8]) -> Bool {
    let upper = raised(name)
    let joined = upper.filter { $0 != UInt8(ascii: "_") && $0 != UInt8(ascii: "-") && $0 != UInt8(ascii: " ") }
    if holdsAny(joined, credentials) || holdsAny(joined, accounts) { return true }
    return upper.split(whereSeparator: { !isASCIIAlphanumeric($0) }).contains { word in
        wholes.contains { $0.elementsEqual(word) }
    }
}

/// Whether a name is a header whose whole value is a credential.
func hidesTheLine(_ name: [UInt8]) -> Bool { hidden.contains(raised(name)) }

/// Whether a path segment names a credential, so the one after it is that
/// credential.
func namesAKey(_ segment: [UInt8]) -> Bool { holdsAny(raised(segment), credentials) }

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
