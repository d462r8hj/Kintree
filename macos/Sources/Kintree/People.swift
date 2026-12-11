// People: list with filter on the left, the person page on the right.
import SwiftUI

struct PeopleView: View {
    @Environment(Doc.self) private var doc
    @State private var filter = ""

    var body: some View {
        let _ = doc.revision
        let all = doc.list("people")
        let q = filter.trimmingCharacters(in: .whitespaces).lowercased()
        let shown = q.isEmpty ? all : all.filter { $0.s("name").lowercased().contains(q) || details($0).lowercased().contains(q) }
        HSplitView {
            VStack(spacing: 0) {
                TextField(T("Liste filtern"), text: $filter)
                    .textFieldStyle(.roundedBorder)
                    .padding(8)
                List(selection: Binding(get: { doc.selected }, set: { doc.selected = $0; doc.revision += 1 })) {
                    ForEach(shown, id: \.handle) { p in
                        HStack(spacing: 10) {
                            Avatar(name: p.s("name"), gender: p.s("gender"))
                            VStack(alignment: .leading, spacing: 1) {
                                Text(p.s("name")).font(.headline).lineLimit(1)
                                let d = details(p)
                                if !d.isEmpty { Text(d).font(.caption).foregroundStyle(.secondary).lineLimit(1) }
                            }
                            Spacer(minLength: 0)
                            if p.b("home") {
                                Image(systemName: "house.fill").foregroundStyle(Color.accentColor).help(T("Hauptperson"))
                            }
                        }
                        .padding(.vertical, 2)
                        .tag(Optional(p.s("handle")))
                        .accessibilityElement(children: .combine)
                        .accessibilityLabel(dots([p.s("name"), details(p), p.b("home") ? T("Hauptperson") : ""]).replacingOccurrences(of: " · ", with: ", "))
                    }
                }
                .contextMenu(forSelectionType: String?.self) { _ in } primaryAction: { sel in
                    if let h = sel.first ?? nil { doc.editingPerson = h }
                }
                .onDeleteCommand { deleteSelected() }
                Text(q.isEmpty ? Tf("{} Personen", all.count) : Tf("{} von {}", shown.count, all.count))
                    .font(.caption).foregroundStyle(.secondary).padding(6)
            }
            .frame(minWidth: 240, idealWidth: 300, maxWidth: 420)
            PersonDetail(handle: doc.selected)
                .frame(minWidth: 380, maxWidth: .infinity)
        }
        .navigationTitle(T("Personen"))
    }

    private func details(_ p: J) -> String { dots([p.s("lifespan"), p.s("birth_place")]) }

    private func deleteSelected() {
        guard let h = doc.selected, !Files.typing else { return }
        PersonActions.delete(h)
    }
}

enum PersonActions {
    @MainActor static func delete(_ handle: String) {
        let doc = Doc.shared
        let name = doc.person(handle)?["summary"].s("name") ?? ""
        let a = NSAlert()
        a.messageText = T("Person löschen?")
        a.informativeText = Tf("„{}“ und ihre Ereignisse werden aus dem Stammbaum entfernt. Mit Strg+Z lässt sich das rückgängig machen.", name).replacingOccurrences(of: "Strg+Z", with: "⌘Z").replacingOccurrences(of: "Ctrl+Z", with: "⌘Z")
        a.addButton(withTitle: T("Löschen")).hasDestructiveAction = true
        a.addButton(withTitle: T("Abbrechen"))
        guard a.runModal() == .alertFirstButtonReturn else { return }
        doc.run("delete", ["kind": "people", "handle": handle])
        doc.selected = doc.home
        doc.revision += 1
    }

    @MainActor static func addRelative(_ kind: String) {
        let doc = Doc.shared
        guard let s = doc.selected, let d = doc.run("person_add", ["relative_of": s, "kind": kind]) else { return }
        created(d["summary"].s("handle"))
    }

    @MainActor static func addChild(_ family: String) {
        guard let d = Doc.shared.run("person_add", ["family": family]) else { return }
        created(d["summary"].s("handle"))
    }

    /// A new person exists: show it and open the editor so the name can be typed right away.
    @MainActor static func created(_ h: String) {
        Doc.shared.openPerson(h)
        Doc.shared.editingPerson = h
    }

    @MainActor static func confirm(_ title: String, _ text: String, _ yes: String) -> Bool {
        let a = NSAlert()
        a.messageText = title
        a.informativeText = text.replacingOccurrences(of: "Strg+Z", with: "⌘Z").replacingOccurrences(of: "Ctrl+Z", with: "⌘Z")
        a.addButton(withTitle: yes)
        a.addButton(withTitle: T("Abbrechen"))
        return a.runModal() == .alertFirstButtonReturn
    }
}

struct PersonDetail: View {
    @Environment(Doc.self) private var doc
    let handle: String?
    @State private var note = ""
    @State private var addingNote = false

    private let grid = [GridItem(.adaptive(minimum: 220, maximum: 320), spacing: 8, alignment: .leading)]

    var body: some View {
        let _ = doc.revision
        if let h = handle, let d = doc.person(h) {
            page(h, d)
                .toolbar { toolbar(d) }
                .alert(T("Notiz hinzufügen"), isPresented: $addingNote) {
                    TextField(T("Text"), text: $note, axis: .vertical)
                    Button(T("Hinzufügen")) {
                        let text = note.trimmingCharacters(in: .whitespacesAndNewlines)
                        if !text.isEmpty { doc.run("add", ["kind": "notes", "text": text, "attach_to": h]) }
                        note = ""
                    }
                    Button(T("Abbrechen"), role: .cancel) { note = "" }
                }
        } else {
            EmptyState(icon: "person", title: T("Keine Person gewählt"), text: T("Wähle links eine Person oder lege mit Strg+Umschalt+N eine neue an.").replacingOccurrences(of: "Strg+Umschalt+N", with: "⇧⌘N").replacingOccurrences(of: "Ctrl+Shift+N", with: "⇧⌘N"))
        }
    }

    @ToolbarContentBuilder
    private func toolbar(_ d: J) -> some ToolbarContent {
        ToolbarItemGroup {
            Button { doc.editingPerson = d["summary"].s("handle") } label: { Label(T("Bearbeiten"), systemImage: "pencil") }
                .help(T("Bearbeiten"))
            Menu {
                ForEach([("father", "Vater"), ("mother", "Mutter"), ("partner", "Partner"), ("child", "Kind"), ("sibling", "Geschwister")], id: \.0) { k, l in
                    Button(T(l)) { PersonActions.addRelative(k) }
                }
            } label: { Label(T("Verwandte hinzufügen"), systemImage: "person.badge.plus") }
                .help(T("Verwandte hinzufügen"))
            Button { doc.addingEvent = (d["summary"].s("handle"), false) } label: { Label(T("Ereignis hinzufügen"), systemImage: "calendar.badge.plus") }
                .help(T("Ereignis hinzufügen"))
            Button { doc.section = "pedigree" } label: { Label(T("Ahnentafel"), systemImage: "point.3.connected.trianglepath.dotted") }
                .help(T("Ahnentafel"))
            Menu {
                Button(T("Als Hauptperson festlegen")) {
                    doc.run("set_home", ["handle": d["summary"].s("handle")])
                    doc.say(T("Hauptperson festgelegt"))
                }
                .disabled(d["summary"].b("home"))
                Divider()
                Button(T("Person löschen"), role: .destructive) { PersonActions.delete(d["summary"].s("handle")) }
            } label: { Label(T("Weitere Aktionen"), systemImage: "ellipsis.circle") }
        }
    }

    private func page(_ h: String, _ d: J) -> some View {
        let s = d["summary"]
        return ScrollView {
            VStack(alignment: .leading, spacing: 6) {
                HStack(alignment: .center, spacing: 16) {
                    Avatar(name: s.s("name"), gender: s.s("gender"), size: 72)
                    VStack(alignment: .leading, spacing: 4) {
                        Text(s.s("name")).font(.largeTitle.bold()).textSelection(.enabled).accessibilityAddTraits(.isHeader)
                        Text(dots([s.s("lifespan"), doc.label("genders", s.s("gender")), s.s("id")])).foregroundStyle(.secondary)
                        HStack(spacing: 6) {
                            if s.b("home") { Pill(text: T("Hauptperson"), accent: true) }
                            if s.b("living") { Pill(text: T("Lebt vermutlich")) }
                            if s.b("private") { Pill(text: T("Privat")) }
                            ForEach(d.a("tags").map { $0.s("name") }, id: \.self) { Pill(text: $0) }
                        }
                    }
                }
                .padding(.bottom, 4)

                Heading(T("Ereignisse"))
                let events = d.a("events")
                if events.isEmpty { Text(T("Noch keine Ereignisse.")).font(.caption).foregroundStyle(.secondary) }
                EventList(events: events, owner: h, family: false)
                linkButton(T("Ereignis hinzufügen"), "plus") { doc.addingEvent = (h, false) }

                Heading(T("Eltern"))
                let parents = [("father", "Vater"), ("mother", "Mutter")].filter { d[$0.0].isObject }
                if parents.isEmpty {
                    Text(T("Keine Eltern eingetragen.")).font(.caption).foregroundStyle(.secondary)
                } else {
                    LazyVGrid(columns: grid, alignment: .leading, spacing: 8) {
                        ForEach(parents, id: \.0) { k, l in PersonCard(person: d[k], role: T(l)) }
                    }
                }
                HStack {
                    if !d["father"].isObject { linkButton(T("Vater hinzufügen"), "plus") { PersonActions.addRelative("father") } }
                    if !d["mother"].isObject { linkButton(T("Mutter hinzufügen"), "plus") { PersonActions.addRelative("mother") } }
                }
                let siblings = d.a("siblings")
                if !siblings.isEmpty {
                    Heading(T("Geschwister"))
                    LazyVGrid(columns: grid, alignment: .leading, spacing: 8) {
                        ForEach(siblings, id: \.handle) { PersonCard(person: $0) }
                    }
                }

                Heading(T("Partner und Kinder"))
                let families = d.a("families")
                if families.isEmpty { Text(T("Keine Partnerschaften eingetragen.")).font(.caption).foregroundStyle(.secondary) }
                ForEach(families, id: \.handle) { fam in familyCard(fam) }
                HStack {
                    linkButton(T("Partner hinzufügen"), "plus") { PersonActions.addRelative("partner") }
                    linkButton(T("Geschwister hinzufügen"), "plus") { PersonActions.addRelative("sibling") }
                }

                let notes = d.a("notes")
                if !notes.isEmpty {
                    Heading(T("Notizen"))
                    ForEach(Array(notes.enumerated()), id: \.offset) { _, n in
                        VStack(alignment: .leading, spacing: 4) {
                            Text(n.s("label")).font(.caption).foregroundStyle(.secondary)
                            Text(n.s("text")).textSelection(.enabled)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(12)
                        .background(RoundedRectangle(cornerRadius: 8).fill(.background.secondary))
                    }
                }
                linkButton(T("Notiz hinzufügen"), "note.text.badge.plus") { addingNote = true }

                let assoc = d.a("associations").filter { $0["person"].isObject }
                if !assoc.isEmpty {
                    Heading(T("Beziehungen"))
                    LazyVGrid(columns: grid, alignment: .leading, spacing: 8) {
                        ForEach(Array(assoc.enumerated()), id: \.offset) { _, a in PersonCard(person: a["person"], role: a.s("rel")) }
                    }
                }
            }
            .frame(maxWidth: 900, alignment: .leading)
            .padding(24)
        }
    }

    private func familyCard(_ fam: J) -> some View {
        let fh = fam.s("handle")
        let kids = fam.a("children")
        return VStack(alignment: .leading, spacing: 8) {
            if fam["spouse"].isObject {
                PersonCard(person: fam["spouse"], role: fam.s("rel_label")).frame(maxWidth: 320)
            } else {
                Text(Tf("{} (ohne Partner)", fam.s("rel_label"))).font(.caption).foregroundStyle(.secondary)
            }
            EventList(events: fam.a("events"), owner: fh, family: true)
            if !kids.isEmpty {
                Text(Tf("Kinder ({})", kids.count)).font(.headline)
                LazyVGrid(columns: grid, alignment: .leading, spacing: 8) {
                    ForEach(kids, id: \.handle) { PersonCard(person: $0) }
                }
            }
            HStack {
                linkButton(T("Kind hinzufügen"), "plus") { PersonActions.addChild(fh) }
                linkButton(T("Familienereignis hinzufügen"), "calendar.badge.plus") { doc.addingEvent = (fh, true) }
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 10).strokeBorder(.separator))
    }

    private func linkButton(_ text: String, _ icon: String, _ action: @escaping () -> Void) -> some View {
        Button(action: action) { Label(text, systemImage: icon) }
            .buttonStyle(.link)
            .padding(.vertical, 2)
    }
}

/// Events as rows with edit and remove buttons.
struct EventList: View {
    @Environment(Doc.self) private var doc
    let events: [J]
    let owner: String
    let family: Bool

    var body: some View {
        if !events.isEmpty {
            VStack(spacing: 0) {
                ForEach(Array(events.enumerated()), id: \.offset) { i, e in
                    if i > 0 { Divider() }
                    row(e)
                }
            }
            .background(RoundedRectangle(cornerRadius: 8).fill(.background.secondary))
        }
    }

    private func row(_ e: J) -> some View {
        var what = e.s("label")
        if !e.s("description").isEmpty { what += " – " + e.s("description") }
        let place = dots([e["date"].s("display"), e.s("place_title")])
        return HStack(spacing: 12) {
            Image(systemName: icon(e.s("symbol"))).frame(width: 20).foregroundStyle(.secondary)
            VStack(alignment: .leading, spacing: 1) {
                Text(what).font(.headline)
                Text(place.isEmpty ? T("ohne Datum und Ort") : place).font(.caption).foregroundStyle(.secondary)
            }
            Spacer()
            Button { doc.editingEvent = (e, family) } label: { Image(systemName: "pencil") }
                .buttonStyle(.borderless).help(Tf("{} bearbeiten", e.s("label")))
                .accessibilityLabel(Tf("{} bearbeiten", e.s("label")))
            Button {
                if PersonActions.confirm(T("Ereignis entfernen?"), Tf("„{}“ wird entfernt.", e.s("label")), T("Entfernen")) {
                    if family { doc.run("delete", ["kind": "events", "handle": e.s("handle")]) } else { doc.run("event_remove", ["person": owner, "event": e.s("handle")]) }
                }
            } label: { Image(systemName: "trash") }
                .buttonStyle(.borderless).help(Tf("{} entfernen", e.s("label")))
                .accessibilityLabel(Tf("{} entfernen", e.s("label")))
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .accessibilityElement(children: .contain)
    }

    private func icon(_ symbol: String) -> String {
        switch symbol {
        case "star": return "star"
        case "cross": return "cross"
        case "drop": return "drop"
        case "flower": return "leaf"
        case "heart": return "heart"
        case "heart-break": return "heart.slash"
        case "briefcase": return "briefcase"
        case "house": return "house"
        case "graduation": return "graduationcap"
        case "airplane": return "airplane"
        case "shield": return "shield"
        case "list": return "list.bullet"
        default: return "calendar"
        }
    }
}
