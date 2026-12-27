import Foundation
import Lunarlight
import LunarlightMessageFormat
import LunarlightRedact
import LunarlightSchedule
import LunarlightSecret
import XCTest

@testable import LunarlightEgress

/// That what says it is `Sendable` is: many tasks use one of it at once.
/// `swift.sh threads` runs these under ThreadSanitizer, which finds what two
/// threads touch with nothing between them.
final class ThreadsTests: XCTestCase {
    private static let tasks = 8

    /// How many of ``tasks`` tasks at once `work` answers true for.
    private func many(_ work: @escaping @Sendable (Int) async throws -> Bool) async -> Int {
        await withTaskGroup(of: Bool.self) { group in
            for task in 0..<ThreadsTests.tasks {
                group.addTask { (try? await work(task)) ?? false }
            }
            return await group.reduce(0) { $0 + ($1 ? 1 : 0) }
        }
    }

    func testAQuestionIsAnsweredOnceHoweverManyAnswerIt() async throws {
        let judge = try Egress()
        let dial = Egress.Dial(host: "api.out-there", port: 443, isTLS: true)
        for _ in 0..<20 {
            guard case .asks(let asked) = try judge.judging(dial) else { return XCTFail("nothing was asked") }
            XCTAssertEqual(try asked.question()["host"]?.asText, "api.out-there")
            let answered = await many { _ in
                _ = try? asked.question()
                guard case .done(let passed) = try asked.answered(["ok": ["192.88.99.10"]]) else { return false }
                return passed["addresses"]?.asTexts == ["192.88.99.10"]
            }
            XCTAssertEqual(answered, 1)
            XCTAssertThrowsError(try asked.question())
        }
    }

    func testOneOfEachIsUsedByManyAtOnce() async throws {
        let secret = Secret("hunter2", named: "API_KEY")
        let learned = try Learned(RedactRules(known: [secret]), Learned.Options(shortest: 4))
        let redactor = try learned.redactor()
        let stream = try redactor.stream()
        let message = try Message("{$n :number}", .mf2)
        let hours = try QuietHours("22:00-07:00", in: try Zone(named: "Europe/Amsterdam"))
        let done = await many { task in
            for _ in 0..<20 {
                try learned.keep(Secret("hunter\(task)-more"))
                _ = try learned.redactor().redact("hunter\(task)-more")
                guard try redactor.redact("a hunter2").text == "a [REDACTED]" else { return false }
                _ = try stream.push(Array("a line\n".utf8))
                let written = try MessageFormatter(locale: "nl").format(message, ["n": .number(MessageNumber(task))])
                guard written.text.contains("\(task)") else { return false }
                _ = try hours.hold(Date(timeIntervalSince1970: Double(task) * 3600))
            }
            return secret.expose() == "hunter2"
        }
        XCTAssertEqual(done, ThreadsTests.tasks)
        _ = try stream.finish()
    }
}
