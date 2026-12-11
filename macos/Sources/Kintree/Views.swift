// Window layout: sidebar, sections, welcome page, toast, sheets; small shared views.
import AppKit
import SwiftUI

/// Texts that reach T() through variables (for `--check-texts`).
enum Tables {
    static let all: [String] = [
        "Vater", "Mutter", "Partner", "Kind", "Geschwister", "Großvater", "Großmutter", "Urgroßvater", "Urgroßmutter",
        "Fundstellen", "Medien", "GEDCOM (.ged)", "Gramps (.gramps)", "Gramps-Paket mit Medien (.gpkg)", "Gramps XML (.gramps.xml)",
        "Tabelle (.csv)", "Vater hinzufügen", "Mutter hinzufügen", "Ansichten", "Listen",
    ]
}

struct RootView: View {
    @Environment(Doc.self) private var doc

    var body: some View {
        @Bindable var doc = doc
        Group {
            if doc.open {
                NavigationSplitView {
                    Sidebar()
                        .navigationSplitViewColumnWidth(min: 200, ideal: 230, max: 300)
                } detail: {
                    SectionView(section: doc.section)
                        .id("\(doc.section)-\(I18n.english)")
                }
            } else {
                WelcomeView()
            }
        }
        .overlay(alignment: .bottom) { ToastView() }
        .sheet(item: Binding(get: { doc.editingPerson.map(Ident.init) }, set: { doc.editingPerson = $0?.id })) { p in
            PersonEditor(handle: p.id)
        }
        .sheet(item: Binding(get: { doc.addingEvent.map { EventTarget(owner: $0.owner, family: $0.family) } }, set: { if $0 == nil { doc.addingEvent = nil } })) { t in
            EventEditor(newFor: t.owner, family: t.family)
        }
        .sheet(item: Binding(get: { doc.editingEvent.map { EventEdit(event: $0.event, family: $0.family) } }, set: { if $0 == nil { doc.editingEvent = nil } })) { e in
            EventEditor(event: e.event, family: e.family)
        }
        .sheet(isPresented: $doc.showExport) { ExportSheet() }
        .onDrop(of: [.fileURL], isTargeted: nil) { providers in
            guard let p = providers.first else { return false }
            _ = p.loadObject(ofClass: URL.self) { url, _ in
                guard let url else { return }
                DispatchQueue.main.async {
                    if Files.treeExtensions.contains(url.pathExtension.lowercased()) {
                        Files.confirmDiscard { Files.openPath(url.path) }
                    } else {
                        Doc.shared.say(T("Bitte eine .gramps-, .gpkg- oder .ged-Datei ablegen."), ok: false)
                    }
                }
            }
            return true
        }
        .navigationTitle(doc.open && !doc.fileName.isEmpty ? doc.fileName : "Kintree")
        .background(WindowEdited(edited: doc.open && doc.dirty))
    }
}

struct Ident: Identifiable { let id: String }
struct EventTarget: Identifiable { let owner: String; let family: Bool; var id: String { owner } }
struct EventEdit: Identifiable { let event: J; let family: Bool; var id: String { event.s("handle") } }

/// Marks the window as edited (dot in the close button) while there are unsaved changes.
struct WindowEdited: NSViewRepresentable {
    let edited: Bool
    func makeNSView(context: Context) -> NSView { NSView() }
    func updateNSView(_ v: NSView, context: Context) {
        DispatchQueue.main.async {
            guard let w = v.window else { return }
            w.isDocumentEdited = edited
            CloseGuard.shared.attach(w)
        }
    }
}

struct Sidebar: View {
    @Environment(Doc.self) private var doc
    @State private var query = ""

    var body: some View {
        @Bindable var doc = doc
        let _ = doc.revision
        List(selection: Binding(get: { doc.section }, set: { if let s = $0 { doc.section = s } })) {
            if !query.trimmingCharacters(in: .whitespaces).isEmpty {
                Section(T("Personen")) {
                    ForEach(doc.list("people", query).prefix(12), id: \.handle) { p in
                        Button {
                            doc.openPerson(p.s("handle"))
                            query = ""
                        } label: {
                            Label(nameLife(p), systemImage: "person")
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
            Section(T("Ansichten")) {
                ForEach(Sections.views, id: \.self) { k in
                    row(k, count: k == "people" ? doc.count("people") : nil)
                }
            }
            Section(T("Listen")) {
                ForEach(Sections.lists, id: \.self) { k in row(k, count: doc.count(k)) }
            }
            Section {
                row("tools", count: nil)
                row("settings", count: nil)
            }
        }
        .searchable(text: $query, placement: .sidebar, prompt: T("Personen suchen"))
        .onSubmit(of: .search) {
            if let first = doc.list("people", query).first {
                doc.openPerson(first.s("handle"))
                query = ""
            }
        }
    }

    private func row(_ key: String, count: Int?) -> some View {
        Label(T(Sections.title(key)), systemImage: Sections.icon(key))
            .badge(count ?? 0)
            .tag(key)
            .accessibilityLabel(count.map { "\(T(Sections.title(key))) (\($0))" } ?? T(Sections.title(key)))
    }
}

extension J {
    var handle: String { s("handle") }
}

struct SectionView: View {
    let section: String

    var body: some View {
        switch section {
        case "people": PeopleView()
        case "pedigree": PedigreeView()
        case "descendants": DescendantsView()
        case "tools": ToolsView()
        case "settings": SettingsView()
        default: ListPageView(kind: section)
        }
    }
}

struct WelcomeView: View {
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                Image(systemName: "person.2.circle")
                    .font(.system(size: 56))
                    .foregroundStyle(.secondary)
                    .accessibilityHidden(true)
                Text(T("Willkommen bei Kintree")).font(.largeTitle.bold()).accessibilityAddTraits(.isHeader)
                Text(T("Freie Ahnenforschung, kompatibel mit Gramps, Gramps Web und GEDCOM. Deine Daten bleiben in deinen Dateien."))
                    .foregroundStyle(.secondary)
                VStack(spacing: 8) {
                    choice("doc.badge.plus", T("Neuer Stammbaum"), T("Mit einer ersten Person beginnen")) { Files.newTree() }
                    choice("folder", T("Stammbaum öffnen …"), T(".gramps, .gpkg oder GEDCOM (.ged)")) { Files.openDialog() }
                    choice("person.2", T("Beispiel ansehen"), T("Familie Brandt über vier Generationen")) { Files.openSample() }
                }
                let recent = Prefs.recent.filter { FileManager.default.fileExists(atPath: $0) }.prefix(5)
                if !recent.isEmpty {
                    Text(T("Zuletzt geöffnet")).font(.headline).padding(.top, 8)
                    ForEach(Array(recent), id: \.self) { r in
                        Button {
                            Files.openPath(r)
                        } label: {
                            VStack(alignment: .leading) {
                                Text((r as NSString).lastPathComponent)
                                Text((r as NSString).deletingLastPathComponent).font(.caption).foregroundStyle(.secondary)
                            }
                        }
                        .buttonStyle(.link)
                    }
                }
                Text(T("Tipp: Dateien lassen sich auch einfach ins Fenster ziehen.")).font(.caption).foregroundStyle(.secondary)
            }
            .frame(maxWidth: 520, alignment: .leading)
            .padding(32)
            .frame(maxWidth: .infinity)
        }
    }

    private func choice(_ icon: String, _ title: String, _ text: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 14) {
                Image(systemName: icon).font(.title2).frame(width: 30)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(.headline)
                    Text(text).font(.caption).foregroundStyle(.secondary)
                }
                Spacer()
                Image(systemName: "chevron.right").foregroundStyle(.tertiary)
            }
            .padding(12)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .background(RoundedRectangle(cornerRadius: 10).fill(.background.secondary))
        .accessibilityLabel(title)
        .accessibilityHint(text)
    }
}

struct ToastView: View {
    @Environment(Doc.self) private var doc

    var body: some View {
        if let t = doc.toast {
            Label(t.text, systemImage: t.ok ? "checkmark.circle.fill" : "exclamationmark.triangle.fill")
                .labelStyle(.titleAndIcon)
                .padding(.horizontal, 14)
                .padding(.vertical, 8)
                .glassEffectIfAvailable()
                .padding(.bottom, 16)
                .transition(.move(edge: .bottom).combined(with: .opacity))
                .task(id: t.id) {
                    AccessibilityNotification.Announcement(t.text).post()
                    try? await Task.sleep(for: .seconds(t.ok ? 3 : 6))
                    if doc.toast?.id == t.id { withAnimation { doc.toast = nil } }
                }
        }
    }
}

extension View {
    @ViewBuilder func glassEffectIfAvailable() -> some View {
        if #available(macOS 26.0, *) {
            self.glassEffect()
        } else {
            self.background(.regularMaterial, in: Capsule())
        }
    }
}

// MARK: - shared bits

func nameLife(_ p: J) -> String {
    p.s("lifespan").isEmpty ? p.s("name") : "\(p.s("name")) (\(p.s("lifespan")))"
}

func dots(_ parts: [String]) -> String { parts.filter { !$0.isEmpty }.joined(separator: " · ") }

func genderColor(_ g: String) -> Color {
    switch g {
    case "M": return Color(red: 0x4A / 255, green: 0x7F / 255, blue: 0xB0 / 255)
    case "F": return Color(red: 0xB0 / 255, green: 0x57 / 255, blue: 0x7A / 255)
    default: return Color(red: 0x7A / 255, green: 0x7F / 255, blue: 0x87 / 255)
    }
}

struct Avatar: View {
    let name: String
    let gender: String
    var size: CGFloat = 36

    var initials: String {
        let w = name.split(separator: " ")
        guard let f = w.first?.first else { return "?" }
        if w.count == 1 { return String(f).uppercased() }
        return (String(f) + String(w.last!.first!)).uppercased()
    }

    var body: some View {
        Text(initials)
            .font(.system(size: size * 0.38, weight: .semibold))
            .foregroundStyle(.white)
            .frame(width: size, height: size)
            .background(Circle().fill(genderColor(gender)))
            .accessibilityHidden(true)
    }
}

struct Pill: View {
    let text: String
    var accent = false
    var body: some View {
        Text(text)
            .font(.caption)
            .padding(.horizontal, 8)
            .padding(.vertical, 2)
            .background(Capsule().fill(accent ? Color.accentColor.opacity(0.18) : Color.secondary.opacity(0.12)))
            .foregroundStyle(accent ? Color.accentColor : Color.primary)
    }
}

/// Clickable card for a related person.
struct PersonCard: View {
    @Environment(Doc.self) private var doc
    let person: J
    var role: String?

    var body: some View {
        Button {
            doc.openPerson(person.s("handle"))
        } label: {
            HStack(spacing: 10) {
                Avatar(name: person.s("name"), gender: person.s("gender"), size: 32)
                VStack(alignment: .leading, spacing: 1) {
                    Text(person.s("name")).font(.headline).lineLimit(1)
                    let sub = dots([role ?? "", person.s("lifespan")])
                    if !sub.isEmpty { Text(sub).font(.caption).foregroundStyle(.secondary).lineLimit(1) }
                }
                Spacer(minLength: 0)
            }
            .padding(8)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .background(RoundedRectangle(cornerRadius: 8).fill(.background.secondary))
        .help(T("Personenseite öffnen"))
        .accessibilityLabel(dots([person.s("name"), role ?? "", person.s("lifespan")]).replacingOccurrences(of: " · ", with: ", "))
    }
}

struct Heading: View {
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View {
        Text(text).font(.headline).padding(.top, 14).accessibilityAddTraits(.isHeader)
    }
}

struct EmptyState: View {
    let icon: String
    let title: String
    let text: String
    var body: some View {
        ContentUnavailableView(title, systemImage: icon, description: Text(text))
    }
}
