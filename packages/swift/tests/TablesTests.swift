import Lunarlight
import LunarlightCloudEvents
import LunarlightDoctor
import LunarlightHLS
import XCTest

/// The constants and the words these modules repeat are their crates', as
/// each crate's `tables.json` writes them. The modules not here read theirs
/// beside their vectors.
final class TablesTests: XCTestCase {
    /// Holds that the words of a type are `names`, in any order.
    private func words<Word: CaseIterable & RawRepresentable>(
        _ type: Word.Type, are names: [String], file: StaticString = #filePath, line: UInt = #line
    ) where Word.RawValue == String {
        XCTAssertEqual(type.allCases.map(\.rawValue).sorted(), names.sorted(), file: file, line: line)
    }

    func testAnEventIsCarriedAsTheCrateCarriesIt() throws {
        let tables = try Vectors.tables("cloudevents")
        XCTAssertEqual(try tables.string("SPEC_VERSION"), Event.specVersion)
        XCTAssertEqual(try tables.string("EVENT_JSON"), EventMessage.eventJSON)
        XCTAssertEqual(try tables.string("BATCH_JSON"), EventMessage.batchJSON)
        XCTAssertEqual(try tables.string("HEADER_PREFIX"), EventMessage.headerPrefix)
        words(EventMessage.Mode.self, are: try tables.strings("MODES"))
    }

    func testAReportIsBoundedAndNamedAsTheCrates() throws {
        let tables = try Vectors.tables("doctor")
        XCTAssertEqual(tables["STEP_SUMMARY"]?.asInt, Report.stepSummary)
        words(Check.Status.self, are: try tables.strings("STATUSES"))
    }

    func testWhatAPlaylistHoldsIsNamedAsTheCrateNamesIt() throws {
        let tables = try Vectors.tables("hls")
        words(Playlist.Kind.self, are: try tables.strings("PLAYLIST_KINDS"))
        words(Playlist.Address.Role.self, are: try tables.strings("ROLES"))
        words(Playlist.Skipped.Reason.self, are: try tables.strings("SKIPS"))
    }

    func testAnExchangeFailsInTheWaysOfTheCrate() throws {
        // The crate records no request that no client sends.
        let ways = try Vectors.tables("cassette").strings("FAILURES") + ["unsendable"]
        words(Unanswered.Way.self, are: ways)
    }
}
