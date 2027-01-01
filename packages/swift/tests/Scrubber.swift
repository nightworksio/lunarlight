import LunarlightRedact
import LunarlightSecret

/// What a line passes through before it is written to a log.
struct Scrubber {
    private let redactor: Redactor

    init(password: Secret) throws {
        redactor = try Redactor(RedactRules(known: [password]))
    }

    func cleaned(_ line: String) throws -> String {
        // "login failed for hunter2" is "login failed for [REDACTED]"
        try redactor.redact(line).text
    }
}
