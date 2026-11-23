import XCTest
@testable import UNITV

final class PipelineTests: XCTestCase {
    func testAppModuleLoads() {
        XCTAssertNotNil(RootView())
    }
}
