// Lists (families, events, places, sources, notes, repositories) with a form for the chosen
// entry, the tools page and the settings page.
import AppKit
import SwiftUI

enum ListKind {
    struct Info { let title: String; let singular: String; let icon: String }

    static func info(_ kind: String) -> Info {
        switch kind {
        case "families": return Info(title: "Familien", singular: "Familie", icon: "figure.2.and.child.holdinghands")
        case "events": return Info(title: "Ereignisse", singular: "Ereignis", icon: "calendar")
        case "places": return Info(title: "Orte", singular: "Ort", icon: "mappin.and.ellipse")
        case "sources": return Info(title: "Quellen", singular: "Quelle", icon: "books.vertical")
        case "notes": return Info(title: "Notizen", singular: "Notiz", icon: "note.text")
        default: return Info(title: "Archive", singular: "Archiv", icon: "archivebox")
        }
    }

    static func canAdd(_ kind: String) -> Bool { ["places", "sources", "notes", "repositories"].contains(kind) }
}

struct ListPageView: View {
    @Environment(Doc.self) private var doc
    let kind: String
    @State private var filter = ""
    @State private var selected: String?
    @State private var adding = false
    @State private var newText = ""

    var body: some View {
        let _ = doc.revision
        let info = ListKind.info(kind)
        let all = doc.list(kind).map { (h: $0.s("handle"), l: label($0), s: sub($0)) }
        let q = filter.trimmingCharacters(in: .whitespaces).lowercased()
        let shown = q.isEmpty ? all : all.filter { $0.l.lowercased().contains(q) || $0.s.lowercased().contains(q) }
        HSplitView {
            VStack(spacing: 0) {
                TextField(T("Liste filtern"), text: $filter).textFieldStyle(.roundedBorder).padding(8)
                List(selection: $selected) {
                    ForEach(shown, id: \.h) { e in
                        VStack(alignment: .leading, spacing: 1) {
                            Text(e.l).font(.headline).lineLimit(1)
                            if !e.s.isEmpty { Text(e.s).font(.caption).foregroundStyle(.secondary).lineLimit(1) }
                        }
                        .padding(.vertical, 2)
                        .tag(Optional(e.h))
                        .accessibilityElement(children: .combine)
                    }
                }
                .onDeleteCommand { delete(all) }
                Text(q.isEmpty ? "\(all.count)" : Tf("{} von {}", shown.count, all.count))
                    .font(.caption).foregroundStyle(.secondary).padding(6)
            }
            .frame(minWidth: 240, idealWidth: 300, maxWidth: 420)
            Group {
                if let h = selected, let o = try? Core.call("get", ["kind": kind, "handle": h]) {
                    EntryForm(kind: kind, original: o, title: label(o), onDelete: { delete(all) })
                        .id("\(h)-\(doc.revision)")
                } else if all.isEmpty {
                    EmptyState(icon: info.icon, title: Tf("Noch keine {}", T(info.title)),
                               text: ListKind.canAdd(kind) ? T("Mit + oder Strg+Umschalt+N legst du einen neuen Eintrag an.").replacingOccurrences(of: "Strg+Umschalt+N", with: "⇧⌘N").replacingOccurrences(of: "Ctrl+Shift+N", with: "⇧⌘N") : T("Einträge entstehen beim Bearbeiten von Personen."))
                } else {
                    EmptyState(icon: info.icon, title: Tf("{} wählen", T(info.singular)), text: T("Wähle links einen Eintrag, um ihn anzusehen und zu bearbeiten."))
                }
            }
            .frame(minWidth: 380, maxWidth: .infinity, maxHeight: .infinity)
        }
        .navigationTitle(T(info.title))
        .toolbar {
            if ListKind.canAdd(kind) {
                Button { adding = true } label: { Label(Tf("{} hinzufügen", T(info.singular)), systemImage: "plus") }
                    .help(Tf("{} hinzufügen", T(info.singular)))
            }
        }
        .alert(Tf("{} hinzufügen", T(info.singular)), isPresented: $adding) {
            TextField(kind == "notes" ? T("Text") : kind == "sources" ? T("Titel") : T("Name"), text: $newText)
            Button(T("Hinzufügen")) {
                let text = newText.trimmingCharacters(in: .whitespacesAndNewlines)
                newText = ""
                if !text.isEmpty, let o = doc.run("add", ["kind": kind, "text": text]) { selected = o.s("handle") }
            }
            Button(T("Abbrechen"), role: .cancel) { newText = "" }
        }
    }

    private func label(_ o: J) -> String {
        let l = o.s("label")
        if !l.isEmpty { return l }
        switch kind {
        case "notes": return T("(leere Notiz)")
        case "families": return T("Familie")
        default: return o.s("id")
        }
    }

    private func sub(_ o: J) -> String {
        switch kind {
        case "places": return dots([doc.label("places", o.s("ptype")), o.s("id")])
        case "notes": return dots([doc.label("notes", o.s("ntype")), o.s("id")])
        case "sources": return dots([o.s("author"), o.s("id")])
        case "families": return dots([doc.label("family_relations", o.s("rel_type")), Tf("{} Kinder", o.a("children").count), o.s("id")])
        default: return o.s("id")
        }
    }

    private func delete(_ all: [(h: String, l: String, s: String)]) {
        guard let h = selected, !Files.typing else { return }
        let l = all.first { $0.h == h }?.l ?? ""
        if PersonActions.confirm(T("Eintrag löschen?"), Tf("„{}“ wird gelöscht und überall entfernt, wo er verwendet wird. Mit Strg+Z lässt sich das rückgängig machen.", l), T("Löschen")) {
            doc.run("delete", ["kind": kind, "handle": h])
            selected = nil
        }
    }
}

/// Form for one list entry; "Apply" writes all fields back with `update`.
struct EntryForm: View {
    @Environment(Doc.self) private var doc
    let kind: String
    let original: J
    let title: String
    let onDelete: () -> Void
    @State private var fields: [String: String] = [:]
    @State private var priv = false
    @State private var loaded = false

    var body: some View {
        Form {
            Section {
                switch kind {
                case "places":
                    text("name", T("Name"))
                    choice("ptype", T("Art"), "places")
                    text("title", T("Vollständiger Titel (leer: aus Name und übergeordnetem Ort)"))
                    text("lat", T("Breite"))
                    text("long", T("Länge"))
                case "sources":
                    text("title", T("Titel"))
                    text("author", T("Autor"))
                    text("pubinfo", T("Veröffentlichung"))
                    text("abbrev", T("Kürzel"))
                case "notes":
                    choice("ntype", T("Art"), "notes")
                    TextEditor(text: bind("text")).frame(minHeight: 200).font(.body).accessibilityLabel(T("Text"))
                case "repositories":
                    text("name", T("Name"))
                    text("rtype", T("Art"))
                case "events":
                    LabeledContent(T("Art"), value: doc.label("events", original.s("etype")))
                    text("description", T("Beschreibung"))
                case "families":
                    choice("rel_type", T("Beziehung"), "family_relations")
                default: EmptyView()
                }
                Toggle(isOn: $priv) {
                    Text(T("Privat"))
                    Text(T("Wird beim Export ausgelassen"))
                }
            } header: {
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(.title2.bold()).foregroundStyle(.primary).accessibilityAddTraits(.isHeader)
                    Text(original.s("id")).font(.caption).foregroundStyle(.secondary)
                }
                .padding(.bottom, 6)
            } footer: {
                if kind == "events" {
                    Text(T("Datum, Ort und Art bearbeitest du über „Ereignis bearbeiten“.")).font(.caption).foregroundStyle(.secondary)
                }
            }
            if kind == "events" {
                Button(T("Ereignis bearbeiten …")) {
                    if let ev = try? Core.call("event", ["handle": original.s("handle")]) {
                        let family = doc.pick("events").first { $0.s("value") == original.s("etype") }?.b("family") ?? false
                        doc.editingEvent = (ev, family)
                    }
                }
            }
            if kind == "families" {
                Section {
                    ForEach([("father", "Vater"), ("mother", "Mutter")], id: \.0) { k, role in
                        if !original.s(k).isEmpty { personLink(original.s(k), T(role)) }
                    }
                    let kids = original.a("children")
                    if !kids.isEmpty {
                        Text(Tf("Kinder ({})", kids.count)).font(.headline)
                        ForEach(kids, id: \.self.str) { personLink($0.s("hlink"), nil) }
                    }
                }
            }
            Section {
                HStack {
                    Button(T("Übernehmen")) { apply() }.keyboardShortcut(.defaultAction)
                    Button(T("Löschen"), role: .destructive) { onDelete() }
                }
            }
        }
        .formStyle(.grouped)
        .onAppear(perform: load)
    }

    private func load() {
        guard !loaded else { return }
        loaded = true
        for k in ["name", "title", "lat", "long", "author", "pubinfo", "abbrev", "text", "rtype", "description", "ptype", "ntype", "rel_type"] {
            fields[k] = original.s(k)
        }
        priv = original.b("private")
    }

    private func bind(_ key: String) -> Binding<String> {
        Binding(get: { fields[key] ?? "" }, set: { fields[key] = $0 })
    }

    private func text(_ key: String, _ title: String) -> some View {
        TextField(title, text: bind(key))
    }

    private func choice(_ key: String, _ title: String, _ list: String) -> some View {
        Picker(title, selection: bind(key)) {
            ForEach(doc.pick(list), id: \.self.str) { o in Text(o.s("label")).tag(o.s("value")) }
            if !doc.pick(list).contains(where: { $0.s("value") == fields[key] }) { Text(fields[key] ?? "").tag(fields[key] ?? "") }
        }
    }

    private func personLink(_ handle: String, _ role: String?) -> some View {
        let p = doc.person(handle)?["summary"]
        let name = p.map(nameLife) ?? handle
        return Button {
            doc.openPerson(handle)
        } label: {
            Label(role.map { "\($0): \(name)" } ?? name, systemImage: "person.crop.circle")
        }
        .buttonStyle(.link)
    }

    private func apply() {
        guard var o = original.dict else { return }
        let keys: [String]
        switch kind {
        case "places": keys = ["name", "ptype", "title", "lat", "long"]
        case "sources": keys = ["title", "author", "pubinfo", "abbrev"]
        case "notes": keys = ["ntype", "text"]
        case "repositories": keys = ["name", "rtype"]
        case "events": keys = ["description"]
        case "families": keys = ["rel_type"]
        default: keys = []
        }
        for k in keys { o[k] = fields[k] ?? "" }
        o["private"] = priv
        o.removeValue(forKey: "label")
        if doc.run("update", ["kind": kind, "object": o]) != nil { doc.say(T("Übernommen")) }
    }
}

extension J: Hashable {
    static func == (a: J, b: J) -> Bool { (a.raw as? NSObject)?.isEqual(b.raw) ?? false }
    func hash(into h: inout Hasher) { h.combine((raw as? NSObject)?.hash ?? 0) }
}

// MARK: - Tools

struct ToolsView: View {
    @Environment(Doc.self) private var doc
    @State private var a: String?
    @State private var b: String?
    @State private var relation = ""
    @State private var relPath = ""
    @State private var dups: [J]?
    @State private var unused: J?
    @State private var estimates: [J]?

    var body: some View {
        let _ = doc.revision
        ScrollView {
            VStack(alignment: .leading, spacing: 8) {
                Heading(T("Überblick"))
                card {
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 120), spacing: 12)], alignment: .leading, spacing: 12) {
                        ForEach([("people", "Personen"), ("families", "Familien"), ("events", "Ereignisse"), ("places", "Orte"), ("sources", "Quellen"), ("citations", "Fundstellen"), ("notes", "Notizen"), ("media", "Medien"), ("repositories", "Archive")], id: \.0) { k, l in
                            VStack(alignment: .leading) {
                                Text("\(doc.count(k))").font(.title.bold()).monospacedDigit()
                                Text(T(l)).font(.caption).foregroundStyle(.secondary)
                            }
                            .accessibilityElement(children: .combine)
                        }
                    }
                    if !doc.path.isEmpty { Text(doc.path).font(.caption).foregroundStyle(.secondary).textSelection(.enabled) }
                }

                Heading(T("Verwandtschaft berechnen"))
                card {
                    HStack {
                        PersonPicker(title: T("Erste Person"), handle: $a)
                        PersonPicker(title: T("Zweite Person"), handle: $b)
                        Button(T("Berechnen")) { relate() }.buttonStyle(.borderedProminent)
                    }
                    if !relation.isEmpty { Text(relation).font(.headline).accessibilityAddTraits(.updatesFrequently) }
                    if !relPath.isEmpty { Text(relPath).foregroundStyle(.secondary) }
                }

                Heading(T("Mögliche Dubletten"))
                card {
                    caption(T("Sucht Personen mit ähnlichem Namen und passenden Lebensdaten. Beim Zusammenführen bleibt die erste Person erhalten und übernimmt Ereignisse, Familien und Notizen der zweiten."))
                    Button(T("Dubletten suchen")) { dups = ((try? Core.call("duplicates"))?.items) ?? [] }
                    if let dups {
                        if dups.isEmpty {
                            Text(T("Keine möglichen Dubletten gefunden."))
                        } else {
                            caption(Tf("{} mögliche Dubletten", dups.count))
                            ForEach(Array(dups.prefix(100).enumerated()), id: \.offset) { _, p in
                                HStack {
                                    VStack(alignment: .leading) {
                                        Text("\(nameLife(p["a"]))  ↔  \(nameLife(p["b"]))")
                                        caption(Tf("Übereinstimmung {} %", p.n("score")))
                                    }
                                    Spacer()
                                    Button(T("Zusammenführen")) {
                                        if PersonActions.confirm(T("Personen zusammenführen?"), Tf("Die zweite Person wird in „{}“ übernommen und dann entfernt. Mit Strg+Z lässt sich das rückgängig machen.", p["a"].s("name")), T("Zusammenführen")) {
                                            doc.run("merge", ["keep": p["a"].s("handle"), "other": p["b"].s("handle")])
                                            self.dups = ((try? Core.call("duplicates"))?.items) ?? []
                                        }
                                    }
                                }
                                Divider()
                            }
                        }
                    }
                }

                Heading(T("Ungenutzte Einträge"))
                card {
                    caption(T("Orte, Quellen, Notizen, Ereignisse und Familien, auf die nichts mehr verweist."))
                    Button(T("Prüfen")) { unused = try? Core.call("unused") }
                    if let u = unused {
                        let total = u.n("total")
                        if total == 0 {
                            Text(T("Alles wird verwendet."))
                        } else {
                            let parts = [("events", "Ereignisse"), ("places", "Orte"), ("sources", "Quellen"), ("citations", "Fundstellen"), ("notes", "Notizen"), ("media", "Medien"), ("repositories", "Archive"), ("families", "Familien")]
                                .filter { !u.a($0.0).isEmpty }.map { "\(T($0.1)): \(u.a($0.0).count)" }
                            Text(Tf("{} ungenutzte Einträge – {}", total, parts.joined(separator: ", ")))
                            Button(T("Ungenutzte entfernen"), role: .destructive) {
                                if PersonActions.confirm(T("Ungenutzte Einträge entfernen?"), Tf("{} Einträge werden entfernt. Mit Strg+Z lässt sich das rückgängig machen.", total), T("Entfernen")) {
                                    doc.run("remove_unused")
                                    unused = try? Core.call("unused")
                                }
                            }
                        }
                    }
                }

                Heading(T("Geburtsjahre schätzen"))
                card {
                    caption(T("Schlägt für Personen ohne Geburtsdatum ein geschätztes Jahr vor – aus Eltern, Kindern, Partnern und Ereignissen."))
                    Button(T("Vorschläge anzeigen")) { estimates = ((try? Core.call("estimate_births"))?.items) ?? [] }
                    if let est = estimates {
                        if est.isEmpty {
                            Text(T("Keine Vorschläge – alle Personen haben ein Geburtsdatum oder es fehlen Anhaltspunkte."))
                        } else {
                            ForEach(Array(est.prefix(200).enumerated()), id: \.offset) { _, e in
                                Text("\(e["person"].s("name")): \(T("um")) \(e.n("year")) – \(e.s("reason"))")
                            }
                            Button(Tf("Alle {} übernehmen", est.count)) {
                                doc.run("apply_estimates")
                                doc.say(T("Geschätzte Geburtsjahre eingetragen"))
                                estimates = nil
                            }
                            .buttonStyle(.borderedProminent)
                        }
                    }
                }

                Heading(T("Pflege"))
                card {
                    HStack {
                        Button(T("IDs neu nummerieren")) { doc.run("reorder_ids"); doc.say(T("IDs neu nummeriert")) }
                        Button(T("Ereignisse chronologisch sortieren")) { doc.run("sort_events"); doc.say(T("Ereignisse sortiert")) }
                    }
                }
            }
            .frame(maxWidth: 900, alignment: .leading)
            .padding(24)
            .frame(maxWidth: .infinity)
        }
        .navigationTitle(T("Werkzeuge"))
    }

    private func relate() {
        relPath = ""
        guard let a, let b else { relation = T("Bitte zwei Personen wählen."); return }
        do {
            let r = try Core.call("relationship", ["a": a, "b": b])
            relation = r.s("text")
            let names = r.a("path").map { $0.s("name") }
            if names.count > 1 { relPath = "\(T("Verbindung:")) \(names.joined(separator: "  →  "))" }
        } catch {
            relation = error.localizedDescription
        }
    }

    private func card<C: View>(@ViewBuilder _ content: () -> C) -> some View {
        VStack(alignment: .leading, spacing: 10) { content() }
            .padding(14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: 10).fill(.background.secondary))
    }

    private func caption(_ s: String) -> some View { Text(s).font(.caption).foregroundStyle(.secondary) }
}

/// Text field that finds a person by name; the chosen handle goes to `handle`.
struct PersonPicker: View {
    @Environment(Doc.self) private var doc
    let title: String
    @Binding var handle: String?
    @State private var text = ""
    @State private var showing = false

    var body: some View {
        TextField(title, text: $text)
            .textFieldStyle(.roundedBorder)
            .frame(minWidth: 180)
            .onChange(of: text) { _, new in
                if let h = handle, doc.person(h)?["summary"].s("name") == new { return }
                handle = nil
                showing = new.trimmingCharacters(in: .whitespaces).count >= 1
            }
            .popover(isPresented: $showing, arrowEdge: .bottom) {
                let hits = doc.list("people", text).prefix(10)
                VStack(alignment: .leading, spacing: 0) {
                    if hits.isEmpty { Text(T("Keine Treffer")).foregroundStyle(.secondary).padding(8) }
                    ForEach(Array(hits), id: \.handle) { p in
                        Button {
                            handle = p.s("handle")
                            text = p.s("name")
                            showing = false
                        } label: {
                            Text(nameLife(p)).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 10).padding(.vertical, 5).contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                }
                .frame(minWidth: 240)
                .padding(.vertical, 4)
            }
            .accessibilityLabel(title)
    }
}

// MARK: - Settings

struct SettingsView: View {
    @Environment(Doc.self) private var doc
    @State private var lang = Prefs.lang
    @State private var researcher = ""
    @State private var email = ""

    var body: some View {
        Form {
            Section(T("Darstellung")) {
                Picker(selection: $lang) {
                    Text(T("Wie das System")).tag("")
                    Text("Deutsch").tag("de")
                    Text("English").tag("en")
                } label: {
                    Text(T("Sprache"))
                    Text(T("Sprache der Oberfläche und der Berichte"))
                }
                .onChange(of: lang) { _, v in
                    Prefs.lang = v
                    I18n.use(v)
                    doc.reloadTypes()
                    doc.revision += 1
                }
                Text(T("Hell und dunkel folgen der Einstellung des Systems.")).font(.caption).foregroundStyle(.secondary)
            }
            if doc.open {
                Section {
                    TextField(T("Forscher"), text: $researcher)
                    TextField(T("E-Mail"), text: $email).textContentType(.emailAddress)
                    Button(T("Übernehmen")) {
                        var h = doc.info["header"].dict ?? [:]
                        h["researcher"] = researcher.trimmingCharacters(in: .whitespaces)
                        h["email"] = email.trimmingCharacters(in: .whitespaces)
                        if doc.run("header_update", ["header": h]) != nil { doc.say(T("Übernommen")) }
                    }
                } header: {
                    Text(T("Stammbaum"))
                } footer: {
                    Text(T("Steht in exportierten Dateien als Bearbeiter")).font(.caption).foregroundStyle(.secondary)
                }
            }
            Section(T("Info")) {
                let version = (try? Core.call("version"))?.s("version") ?? ""
                LabeledContent("Kintree") {
                    Link("github.com/d462r8hj/Kintree", destination: URL(string: "https://github.com/d462r8hj/Kintree")!)
                }
                Text(Tf("Version {} · MIT-Lizenz · kompatibel mit Gramps und GEDCOM", version)).font(.caption).foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
        .frame(maxWidth: 720)
        .frame(maxWidth: .infinity)
        .navigationTitle(T("Einstellungen"))
        .onAppear {
            researcher = doc.info["header"].s("researcher")
            email = doc.info["header"].s("email")
        }
    }
}
