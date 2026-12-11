// SPDX-License-Identifier: MPL-2.0
import XCTest

/// Opens every bundled model the way a person would and checks that its 3D view appears, and
/// the app answers, within a few seconds. Work on the main actor while a model opens (drawing a
/// snapshot, writing a USDZ) freezes the screen without any error, so this is timed.
final class ViewingModelsUITests: XCTestCase {
    /// How long a bundled model may take, from the tap to a 3D view the app is ready to use.
    /// The bundled files are a few kilobytes; reading one takes milliseconds.
    static let limit: TimeInterval = 5

    override func setUp() {
        continueAfterFailure = false
    }

    @MainActor
    func testBundledModelsOpen() throws {
        let app = XCUIApplication()
        app.launch()
        for name in ["Pair", "Cube"] {
            showModels(in: app)
            let row = app.buttons[name].firstMatch
            XCTAssertTrue(row.waitForExistence(timeout: 10), "\(name) is listed")

            let start = Date()
            row.tap()
            let view = app.descendants(matching: .any).matching(NSPredicate(format: "label == '3D View'")).firstMatch
            XCTAssertTrue(view.waitForExistence(timeout: Self.limit), "\(name)'s 3D view appears")
            let share = app.buttons["Share"].firstMatch
            XCTAssertTrue(share.waitForExistence(timeout: Self.limit), "\(name) can be shared")
            XCTAssertTrue(share.isEnabled, "\(name) can be shared")
            let elapsed = Date().timeIntervalSince(start)
            XCTAssertLessThan(elapsed, Self.limit, "\(name) opened in \(elapsed) s")

            let shot = XCTAttachment(screenshot: app.screenshot())
            shot.name = name
            shot.lifetime = .keepAlways
            add(shot)
        }
    }

    /// Brings the list of models on screen: back on iPhone, the sidebar on iPad.
    @MainActor
    private func showModels(in app: XCUIApplication) {
        if app.staticTexts["Models"].firstMatch.isHittable { return }
        let back = app.navigationBars.buttons.matching(NSPredicate(format: "label IN {'Models', 'Back'}")).firstMatch
        let sidebar = app.buttons["Show Sidebar"].firstMatch
        if back.exists {
            back.tap()
        } else if sidebar.exists {
            sidebar.tap()
        }
    }
}
