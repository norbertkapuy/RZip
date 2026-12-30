import Cocoa
import FinderSync

@objc(RZipFinder)
final class RZipFinder: FIFinderSync {
    private let app = Bundle.main.bundleURL.deletingLastPathComponent()
        .deletingLastPathComponent().deletingLastPathComponent()
    private let hu = Locale.preferredLanguages.first?.hasPrefix("hu") == true

    private enum Command: Int {
        case pack = 1, zip, seven, password, here, folder
    }

    override init() {
        super.init()
        FIFinderSyncController.default().directoryURLs = [URL(fileURLWithPath: "/", isDirectory: true)]
    }

    override func menu(for kind: FIMenuKind) -> NSMenu? {
        guard kind == .contextualMenuForItems,
              let urls = FIFinderSyncController.default().selectedItemURLs(),
              !urls.isEmpty, urls.allSatisfy({ $0.isFileURL }) else { return nil }
        let menu = NSMenu()
        let sub = NSMenu(title: "RZip")
        func item(_ parent: NSMenu, _ en: String, _ magyar: String, _ command: Command) -> NSMenuItem {
            let entry = parent.addItem(withTitle: hu ? magyar : en, action: #selector(run(_:)), keyEquivalent: "")
            entry.target = self
            entry.tag = command.rawValue
            return entry
        }
        let icon = NSWorkspace.shared.icon(forFile: app.path)
        icon.size = NSSize(width: 16, height: 16)
        item(menu, "Compress with RZip…", "Tömörítés RZippel…", .pack).image = icon
        let more = menu.addItem(withTitle: "RZip", action: nil, keyEquivalent: "")
        more.image = icon
        more.submenu = sub
        _ = item(sub, "Compress to ZIP", "Tömörítés ZIP-be", .zip)
        _ = item(sub, "Compress to 7Z", "Tömörítés 7z-be", .seven)
        _ = item(sub, "Compress with Password…", "Tömörítés jelszóval…", .password)
        if urls.count == 1 && !urls[0].hasDirectoryPath {
            sub.addItem(.separator())
            _ = item(sub, "Extract Here", "Kibontás ide", .here)
            _ = item(sub, "Extract to Folder…", "Kibontás mappába…", .folder)
        }
        return menu
    }

    @objc private func run(_ sender: NSMenuItem) {
        guard let command = Command(rawValue: sender.tag),
              let urls = FIFinderSyncController.default().selectedItemURLs(),
              !urls.isEmpty, urls.allSatisfy({ $0.isFileURL }) else { return }
        let directory = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("tmp", isDirectory: true)
        let request = directory.appendingPathComponent(UUID().uuidString + ".rziprequest")
        do {
            let fields = [String(describing: command)] + urls.map { $0.path }
            try Data(fields.joined(separator: "\0").utf8).write(to: request, options: .atomic)
            NSWorkspace.shared.open([request], withApplicationAt: app,
                configuration: NSWorkspace.OpenConfiguration()) { _, error in
                if let error = error {
                    try? FileManager.default.removeItem(at: request)
                    NSLog("RZip: %@", error.localizedDescription)
                }
            }
        } catch { NSLog("RZip: %@", error.localizedDescription) }
    }
}
