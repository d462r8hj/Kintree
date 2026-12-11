// App, menus, files (open, save, export, asking to save), opening from Finder and the test mode.
//
// Kintree [file]            open a .gramps, .gpkg or .ged file
// Kintree --demo            open the example family
// Kintree --screenshot f    write a PNG of the window and quit; KINTREE_VIEW picks the page
//                           (people, pedigree, descendants, families, places, tools, settings,
//                           welcome, edit), KINTREE_LANG the language.
import AppKit
import SwiftUI
import UniformTypeIdentifiers

@main
struct KintreeApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) var delegate
    @State private var doc = Doc.shared

    var body: some Scene {
        WindowGroup("Kintree", id: "main") {
            RootView()
                .environment(doc)
                .frame(minWidth: 720, minHeight: 480)
        }
        .defaultSize(width: 1280, height: 840)
        .commands { KintreeCommands(doc: doc) }
    }
}

struct KintreeCommands: Commands {
    let doc: Doc
    @Environment(\.openWindow) private var openWindow

    var body: some Commands {
        let _ = WindowOpener.remember(openWindow)
        CommandGroup(replacing: .newItem) {
            Button(T("Neuer Stammbaum")) { Files.newTree() }.keyboardShortcut("n")
            Button(T("Öffnen …")) { Files.openDialog() }.keyboardShortcut("o")
            Menu(T("Zuletzt geöffnet")) {
                ForEach(Prefs.recent.filter { FileManager.default.fileExists(atPath: $0) }, id: \.self) { p in
                    Button((p as NSString).lastPathComponent) { Files.confirmDiscard { Files.openPath(p) } }
                }
            }
            Button(T("Beispiel-Stammbaum öffnen")) { Files.openSample() }
        }
        CommandGroup(replacing: .saveItem) {
            Button(T("Speichern")) { Files.save(ask: false) }.keyboardShortcut("s").disabled(!doc.open)
            Button(T("Speichern unter …")) { Files.save(ask: true) }.keyboardShortcut("s", modifiers: [.command, .shift]).disabled(!doc.open)
            Button(T("Exportieren …")) { doc.showExport = true }.keyboardShortcut("e").disabled(!doc.open)
        }
        CommandGroup(replacing: .undoRedo) {
            Button(T("Rückgängig")) { if !Files.typing { doc.undo() } else { NSApp.sendAction(Selector(("undo:")), to: nil, from: nil) } }.keyboardShortcut("z")
            Button(T("Wiederholen")) { if !Files.typing { doc.redo() } else { NSApp.sendAction(Selector(("redo:")), to: nil, from: nil) } }.keyboardShortcut("z", modifiers: [.command, .shift])
        }
        CommandMenu(T("Stammbaum")) {
            Button(T("Neue Person")) { Files.addPerson() }.keyboardShortcut("n", modifiers: [.command, .shift]).disabled(!doc.open)
            Button(T("Person bearbeiten …")) { if let s = doc.selected { doc.editingPerson = s } }.keyboardShortcut("e", modifiers: [.command, .option]).disabled(doc.selected == nil)
            Button(T("Ereignis hinzufügen")) { if let s = doc.selected { doc.addingEvent = (s, false) } }.disabled(doc.selected == nil)
            Divider()
            Button(T("Als Hauptperson festlegen")) { if let s = doc.selected { doc.run("set_home", ["handle": s]); doc.say(T("Hauptperson festgelegt")) } }.disabled(doc.selected == nil)
        }
        CommandGroup(after: .sidebar) {
            ForEach(Array(Sections.navigable.enumerated()), id: \.offset) { i, key in
                if i < 9 {
                    Button(T(Sections.title(key))) { doc.section = key }
                        .keyboardShortcut(KeyEquivalent(Character("\(i + 1)")), modifiers: .command)
                        .disabled(!doc.open)
                } else {
                    Button(T(Sections.title(key))) { doc.section = key }.disabled(!doc.open)
                }
            }
            Button(T("Werkzeuge")) { doc.section = "tools" }.disabled(!doc.open)
            Divider()
        }
        CommandGroup(replacing: .help) {
            Link(T("Kintree auf GitHub"), destination: URL(string: "https://github.com/d462r8hj/Kintree")!)
        }
    }
}

enum Sections {
    static let views = ["people", "pedigree", "descendants"]
    static let lists = ["families", "events", "places", "sources", "notes", "repositories"]
    static var navigable: [String] { views + lists }

    static func title(_ key: String) -> String {
        switch key {
        case "people": return "Personen"
        case "pedigree": return "Ahnentafel"
        case "descendants": return "Nachkommen"
        case "tools": return "Werkzeuge"
        case "settings": return "Einstellungen"
        default: return ListKind.info(key).title
        }
    }

    static func icon(_ key: String) -> String {
        switch key {
        case "people": return "person.2"
        case "pedigree": return "point.3.connected.trianglepath.dotted"
        case "descendants": return "list.bullet.indent"
        case "tools": return "wrench.and.screwdriver"
        case "settings": return "gearshape"
        default: return ListKind.info(key).icon
        }
    }
}

// MARK: - Files

@MainActor
enum Files {
    static let treeExtensions = ["gramps", "gpkg", "ged", "gedcom", "xml"]

    /// True while a text field has the keyboard focus (then ⌘Z and Delete belong to it).
    static var typing: Bool { NSApp.keyWindow?.firstResponder is NSTextView }

    /// Ask before an unsaved tree is replaced; `then` runs when it may go.
    static func confirmDiscard(_ then: () -> Void) {
        let doc = Doc.shared
        guard doc.open, doc.dirty else { then(); return }
        let a = NSAlert()
        a.messageText = T("Änderungen speichern?")
        a.informativeText = Tf("„{}“ hat ungesicherte Änderungen.", doc.fileName)
        a.addButton(withTitle: T("Speichern"))
        a.addButton(withTitle: T("Abbrechen"))
        a.addButton(withTitle: T("Nicht speichern"))
        switch a.runModal() {
        case .alertFirstButtonReturn: if save(ask: false) { then() }
        case .alertThirdButtonReturn: then()
        default: break
        }
    }

    static func newTree() {
        confirmDiscard {
            let doc = Doc.shared
            if doc.load("new"), let h = doc.home {
                doc.openPerson(h)
                doc.editingPerson = h
            }
        }
    }

    static func openSample() { confirmDiscard { Doc.shared.load("sample") } }

    static func openDialog() {
        confirmDiscard {
            let p = NSOpenPanel()
            p.title = T("Stammbaum öffnen …")
            p.allowedContentTypes = treeExtensions.compactMap { UTType(filenameExtension: $0) }
            p.allowsOtherFileTypes = true
            if p.runModal() == .OK, let url = p.url { openPath(url.path) }
        }
    }

    static func openPath(_ path: String, quiet: Bool = false) {
        let doc = Doc.shared
        guard doc.load("open", ["path": path]) else {
            if quiet { Prefs.lastFile = nil }
            return
        }
        // only .gramps files are saved back in place; others get "Save as"
        if !doc.path.isEmpty { Prefs.remember(path) } else { Prefs.recent = [path] + Prefs.recent.filter { $0 != path } }
        NSDocumentController.shared.noteNewRecentDocumentURL(URL(fileURLWithPath: path))
        if !quiet {
            doc.say(Tf("„{}“ geöffnet: {} Personen, {} Familien", (path as NSString).lastPathComponent, doc.count("people"), doc.count("families")))
        }
    }

    @discardableResult
    static func save(ask: Bool) -> Bool {
        let doc = Doc.shared
        guard doc.open else { return false }
        var path = ask ? "" : doc.path
        if path.isEmpty {
            let p = NSSavePanel()
            p.title = T("Speichern unter …")
            let name = doc.fileName.isEmpty ? T("Stammbaum") : doc.fileName
            p.nameFieldStringValue = (name as NSString).deletingPathExtension + ".gramps"
            if let t = UTType(filenameExtension: "gramps") { p.allowedContentTypes = [t] }
            guard p.runModal() == .OK, let url = p.url else { return false }
            path = url.path
        }
        guard doc.run("save", ["path": path]) != nil else { return false }
        Prefs.remember(path)
        doc.say(Tf("Gesichert: {}", path))
        return true
    }

    static func export(kind: String, excludePrivate: Bool, protectLiving: Bool) {
        let doc = Doc.shared
        let ext = doc.pick("export").first { $0.s("value") == kind }?.s("extension").trimmingCharacters(in: CharacterSet(charactersIn: ".")) ?? kind
        let p = NSSavePanel()
        p.title = T("Exportieren …")
        let name = doc.fileName.isEmpty ? T("Stammbaum") : (doc.fileName as NSString).deletingPathExtension
        p.nameFieldStringValue = "\(name).\(ext)"
        p.allowsOtherFileTypes = true
        guard p.runModal() == .OK, let url = p.url else { return }
        do {
            try Core.call("export", ["path": url.path, "kind": kind, "exclude_private": excludePrivate, "protect_living": protectLiving])
            doc.say(Tf("Exportiert: {}", url.path))
        } catch {
            doc.say(error.localizedDescription, ok: false)
        }
    }

    static func addPerson() {
        let doc = Doc.shared
        guard doc.open, let d = doc.run("person_add") else { return }
        let h = d["summary"].s("handle")
        doc.openPerson(h)
        doc.editingPerson = h
    }
}

/// AppKit opens no window when the app starts with files to open (Finder, command line);
/// then one is opened here.
@MainActor
enum WindowOpener {
    private static var action: OpenWindowAction?

    static func remember(_ a: OpenWindowAction) { if action == nil { action = a } }

    static func ensure() {
        if NSApp.windows.contains(where: { $0.isVisible && $0.frame.width > 400 }) { return }
        action?(id: "main")
    }
}

// MARK: - App delegate

final class AppDelegate: NSObject, NSApplicationDelegate {
    private var screenshotPath: String?
    private var pendingFiles: [String] = []

    func applicationWillFinishLaunching(_ notification: Notification) {
        let args = CommandLine.arguments
        if let i = args.firstIndex(of: "--screenshot"), i + 1 < args.count {
            screenshotPath = args[i + 1]
            // a check must never take the focus from what the person is doing
            NSApp.setActivationPolicy(.accessory)
        }
    }

    @MainActor
    func applicationDidFinishLaunching(_ notification: Notification) {
        let doc = Doc.shared
        let env = ProcessInfo.processInfo.environment
        if CommandLine.arguments.contains("--check-texts") {
            checkTexts()
            return
        }
        I18n.use(env["KINTREE_LANG"] ?? Prefs.lang)
        doc.reloadTypes()
        let args = CommandLine.arguments.dropFirst()
        let file = args.first { !$0.hasPrefix("-") && Files.treeExtensions.contains(($0 as NSString).pathExtension.lowercased()) }
        if args.contains("--demo") {
            doc.load("sample")
        } else if let f = file ?? pendingFiles.first {
            Files.openPath(f)
        } else if let last = Prefs.lastFile, FileManager.default.fileExists(atPath: last) {
            Files.openPath(last, quiet: true)
        }
        pendingFiles = []
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { WindowOpener.ensure() }
        if let path = screenshotPath {
            switch env["KINTREE_VIEW"] ?? "" {
            case "", "people": break
            case "welcome": doc.open = false
            case "edit": doc.editingPerson = doc.selected
            case let v: doc.section = v
            }
            scheduleScreenshot(path)
        }
    }

    @MainActor
    func application(_ application: NSApplication, open urls: [URL]) {
        let paths = urls.map(\.path)
        guard Doc.shared.types.dict != nil else { pendingFiles += paths; return }
        if let p = paths.first { Files.confirmDiscard { Files.openPath(p) } }
        WindowOpener.ensure()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    @MainActor
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        var reply = NSApplication.TerminateReply.terminateCancel
        Files.confirmDiscard { reply = .terminateNow }
        return reply
    }

    /// Picture of our own window as the window server composited it (own windows need no
    /// screen-recording permission). Looked up at run time: hidden from newer SDK headers.
    private static func windowImage(_ window: NSWindow) -> CGImage? {
        typealias Capture = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?
        guard let handle = dlopen("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics", RTLD_NOW),
              let sym = dlsym(handle, "CGWindowListCreateImage") else { return nil }
        let capture = unsafeBitCast(sym, to: Capture.self)
        return capture(.null, 1 << 3, UInt32(window.windowNumber), (1 << 0) | (1 << 3))?.takeRetainedValue()
    }

    @MainActor
    private func scheduleScreenshot(_ path: String) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 3) {
            let main = NSApp.windows.first { $0.isVisible && $0.contentView != nil && $0.frame.width > 400 }
            let window = main?.attachedSheet ?? main
            var ok = false
            if let window, let cg = Self.windowImage(window) {
                let rep = NSBitmapImageRep(cgImage: cg)
                if let data = rep.representation(using: .png, properties: [:]) {
                    let url = URL(fileURLWithPath: path)
                    try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
                    ok = (try? data.write(to: url)) != nil
                }
            }
            // fallback: draw the view hierarchy (no window chrome, no glass)
            if !ok, let window, let view = window.contentView?.superview ?? window.contentView {
                view.layoutSubtreeIfNeeded()
                if let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds) {
                    view.cacheDisplay(in: view.bounds, to: rep)
                    if let data = rep.representation(using: .png, properties: [:]) {
                        ok = (try? data.write(to: URL(fileURLWithPath: path))) != nil
                    }
                }
            }
            if !ok {
                let all = NSApp.windows.map { "\($0.className) \($0.isVisible) \($0.frame)" }.joined(separator: "\n")
                FileHandle.standardError.write(Data("screenshot failed\n\(all)\n".utf8))
            } else { print("wrote \(path)") }
            exit(ok ? 0 : 1)
        }
    }

    /// `--check-texts`: every German text in the sources has an English translation.
    @MainActor
    private func checkTexts() {
        let dir = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        var keys = Set<String>()
        let files = (try? FileManager.default.contentsOfDirectory(atPath: dir.path)) ?? []
        let pattern = try! NSRegularExpression(pattern: #"\bTf?\("((?:[^"\\]|\\.)*)""#)
        for f in files where f.hasSuffix(".swift") && f != "DesignSystem.swift" {
            let src = (try? String(contentsOf: dir.appendingPathComponent(f), encoding: .utf8)) ?? ""
            for m in pattern.matches(in: src, range: NSRange(src.startIndex..., in: src)) {
                if let r = Range(m.range(at: 1), in: src) { keys.insert(String(src[r])) }
            }
        }
        for k in Sections.navigable + ["tools", "settings"] { keys.insert(Sections.title(k)) }
        for k in Sections.lists { keys.insert(ListKind.info(k).singular) }
        keys.formUnion(Tables.all)
        let missing = keys.filter { !$0.isEmpty && !I18n.known($0) }.sorted()
        if missing.isEmpty { print("all \(keys.count) texts translated"); exit(0) }
        print("\(missing.count) texts without English translation:\n" + missing.joined(separator: "\n"))
        exit(1)
    }
}

/// Asks to save before the window closes: sits in front of SwiftUI's own window delegate and
/// passes everything else on to it.
final class CloseGuard: NSObject, NSWindowDelegate {
    static let shared = CloseGuard()
    private weak var inner: NSWindowDelegate?

    @MainActor
    func attach(_ w: NSWindow) {
        guard w.delegate !== self else { return }
        inner = w.delegate
        w.delegate = self
    }

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        var ok = false
        MainActor.assumeIsolated { Files.confirmDiscard { ok = true } }
        return ok && (inner?.windowShouldClose?(sender) ?? true)
    }

    override func responds(to aSelector: Selector!) -> Bool {
        super.responds(to: aSelector) || (inner?.responds(to: aSelector) ?? false)
    }

    override func forwardingTarget(for aSelector: Selector!) -> Any? {
        if inner?.responds(to: aSelector) == true { return inner }
        return super.forwardingTarget(for: aSelector)
    }
}
