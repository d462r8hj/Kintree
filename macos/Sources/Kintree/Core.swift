// Bridge to the Rust core (kt_call / kt_free, see docs/core-api.md), the open tree as the
// window sees it, texts and settings.
import CKintree
import Foundation
import Observation

// MARK: - JSON

/// Read-only view of a JSON value from the core.
struct J {
    let raw: Any

    init(_ raw: Any?) { self.raw = raw ?? NSNull() }

    var dict: [String: Any]? { raw as? [String: Any] }
    var isObject: Bool { raw is [String: Any] }
    var isNull: Bool { raw is NSNull }
    subscript(_ key: String) -> J { J(dict?[key]) }

    var str: String {
        if let s = raw as? String { return s }
        if let n = raw as? NSNumber, CFGetTypeID(n) != CFBooleanGetTypeID() { return n.stringValue }
        return ""
    }
    func s(_ key: String) -> String { self[key].str }
    func b(_ key: String) -> Bool { (dict?[key] as? Bool) ?? false }
    func n(_ key: String) -> Int { (dict?[key] as? NSNumber)?.intValue ?? 0 }
    func a(_ key: String) -> [J] { self[key].items }
    var items: [J] { ((raw as? [Any]) ?? []).map { J($0) } }
}

enum Core {
    struct Failure: LocalizedError {
        let message: String
        var errorDescription: String? { message }
    }

    /// Runs one command.
    @discardableResult
    static func call(_ cmd: String, _ args: [String: Any] = [:]) throws -> J {
        var req = args
        req["cmd"] = cmd
        let data = try JSONSerialization.data(withJSONObject: req)
        let text = String(decoding: data, as: UTF8.self)
        guard let raw = text.withCString({ kt_call($0) }) else { throw Failure(message: "Keine Antwort vom Kern") }
        defer { kt_free(raw) }
        let answer = String(cString: raw)
        guard let obj = try JSONSerialization.jsonObject(with: Data(answer.utf8), options: [.fragmentsAllowed]) as? [String: Any] else {
            throw Failure(message: "Ungültige Antwort vom Kern")
        }
        if obj["ok"] as? Bool == true { return J(obj["data"]) }
        throw Failure(message: obj["error"] as? String ?? "?")
    }
}

// MARK: - Texts

/// German texts are the keys. English comes from the core's table (`tr`) and from the desktop
/// apps' own tables (windows.json, shared, and linux.json), copied into the app bundle.
enum I18n {
    nonisolated(unsafe) static var english = false
    nonisolated(unsafe) private static var cache: [String: String] = [:]
    nonisolated(unsafe) private static var extra: [String: String] = {
        var m: [String: String] = [:]
        for name in ["windows", "linux", "mac"] {
            let candidates = [
                Bundle.main.resourceURL?.appendingPathComponent("strings/\(name).json"),
                URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../\(name == "windows" ? "windows/Kintree/Strings" : name == "linux" ? "linux/strings" : "macos/strings")/\(name).json"),
            ]
            for url in candidates.compactMap({ $0 }) {
                if let data = try? Data(contentsOf: url), let d = try? JSONDecoder().decode([String: String].self, from: data) {
                    m.merge(d) { _, new in new }
                    break
                }
            }
        }
        return m
    }()

    /// "" = like the system, "de" or "en".
    static func use(_ choice: String) {
        switch choice {
        case "en": english = true
        case "de": english = false
        default: english = !(Locale.preferredLanguages.first ?? "en").lowercased().hasPrefix("de")
        }
        cache = [:]
        _ = try? Core.call("set_lang", ["lang": english ? "en" : "de"])
    }

    static func t(_ de: String) -> String {
        guard english, !de.isEmpty else { return de }
        if let hit = cache[de] { return hit }
        let en = extra[de] ?? ((try? Core.call("tr", ["text": de]))?.str).flatMap { $0.isEmpty ? nil : $0 } ?? de
        cache[de] = en
        return en
    }

    /// Is there an English text for this key? (self-check, see `--check-texts`)
    static func known(_ de: String) -> Bool {
        if extra[de] != nil { return true }
        let saved = english
        use("en")
        defer { use(saved ? "en" : "de") }
        return ((try? Core.call("tr", ["text": de]))?.str ?? de) != de
    }
}

func T(_ de: String) -> String { I18n.t(de) }

/// Translate and fill "{}" placeholders in order.
func Tf(_ de: String, _ args: Any...) -> String {
    var out = ""
    var rest = Substring(T(de))
    var it = args.makeIterator()
    while let r = rest.range(of: "{}") {
        out += rest[..<r.lowerBound]
        out += it.next().map { "\($0)" } ?? ""
        rest = rest[r.upperBound...]
    }
    return out + rest
}

// MARK: - Settings

enum Prefs {
    static let defaults: UserDefaults = {
        if let dir = ProcessInfo.processInfo.environment["KINTREE_CONFIG_DIR"], !dir.isEmpty {
            return UserDefaults(suiteName: "kintree-test-\(abs(dir.hashValue))") ?? .standard
        }
        return .standard
    }()
    static var lang: String {
        get { defaults.string(forKey: "lang") ?? "" }
        set { defaults.set(newValue, forKey: "lang") }
    }
    static var recent: [String] {
        get { defaults.stringArray(forKey: "recent") ?? [] }
        set { defaults.set(Array(newValue.prefix(8)), forKey: "recent") }
    }
    static var lastFile: String? {
        get { defaults.string(forKey: "lastFile") }
        set { defaults.set(newValue, forKey: "lastFile") }
    }
    static var generations: Int {
        get { let g = defaults.integer(forKey: "generations"); return (3...6).contains(g) ? g : 4 }
        set { defaults.set(newValue, forKey: "generations") }
    }
    static func remember(_ path: String) {
        lastFile = path
        recent = [path] + recent.filter { $0 != path }
    }
}

// MARK: - Document

struct Toast: Equatable {
    let text: String
    let ok: Bool
    let id = UUID()
}

/// The open tree: info, pickers, the selected person and the current section.
@MainActor @Observable
final class Doc {
    static let shared = Doc()

    var info = J(nil)
    var types = J(nil)
    var selected: String?
    var open = false
    /// Bumped on every change; views read it so they rebuild.
    var revision = 0
    var section = "people"
    var toast: Toast?
    /// Sheets
    var editingPerson: String?
    var addingEvent: (owner: String, family: Bool)?
    var editingEvent: (event: J, family: Bool)?
    var showExport = false

    var dirty: Bool { info.b("dirty") }
    var fileName: String { info.s("file_name") }
    var path: String { info.s("path") }
    var home: String? { let h = info.s("home"); return h.isEmpty ? nil : h }
    func count(_ kind: String) -> Int { info["counts"].n(kind) }
    func pick(_ list: String) -> [J] { types.a(list) }
    func label(_ list: String, _ value: String) -> String {
        pick(list).first { $0.s("value") == value }?.s("label") ?? value
    }

    func say(_ text: String, ok: Bool = true) { toast = Toast(text: text, ok: ok) }

    func reloadTypes() { types = (try? Core.call("types")) ?? J(nil) }

    private func update(_ newInfo: J? = nil) {
        if let i = newInfo, !i["counts"].isNull { info = i } else { info = (try? Core.call("info")) ?? J(nil) }
        if let s = selected, (try? Core.call("get", ["kind": "people", "handle": s])) == nil { selected = nil }
        if selected == nil { selected = home }
    }

    /// Runs a changing command and refreshes; errors become a toast.
    @discardableResult
    func run(_ cmd: String, _ args: [String: Any] = [:]) -> J? {
        do {
            let data = try Core.call(cmd, args)
            update()
            revision += 1
            return data
        } catch {
            say(error.localizedDescription, ok: false)
            return nil
        }
    }

    /// new, sample or open: the tree is replaced.
    @discardableResult
    func load(_ cmd: String, _ args: [String: Any] = [:]) -> Bool {
        do {
            update(try Core.call(cmd, args))
            open = true
            selected = home
            section = "people"
            revision += 1
            return true
        } catch {
            say(error.localizedDescription, ok: false)
            return false
        }
    }

    func person(_ handle: String) -> J? { try? Core.call("person", ["handle": handle]) }
    func list(_ kind: String, _ query: String = "") -> [J] { ((try? Core.call("list", ["kind": kind, "query": query]))?.items) ?? [] }

    func undo() { if info.b("can_undo") { run("undo") } }
    func redo() { if info.b("can_redo") { run("redo") } }

    func openPerson(_ handle: String) {
        selected = handle
        section = "people"
        revision += 1
    }
}
