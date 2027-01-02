import LunarlightSecret
import XCTest

/// The type the documentation opens with, in Scrubber.swift, cleans a line as its comment says.
final class FirstTests: XCTestCase {
    func testTheFirstTypeWritesNoSecret() throws {
        let password = Secret("hunter2")
        XCTAssertEqual("\(password)", "[REDACTED]")
        let scrubber = try Scrubber(password: password)
        XCTAssertEqual(try scrubber.cleaned("login failed for hunter2"), "login failed for [REDACTED]")
    }
}
