// Edit sheets: person, event, export; and the date and place fields they use.
import SwiftUI

/// Sheet frame: a grouped form with Cancel and a confirm button.
struct EditSheet<Content: View>: View {
    @Environment(\.dismiss) private var dismiss
    let title: String
    let confirm: String
    let onConfirm: () -> Void
    @ViewBuilder let content: () -> Content

    var body: some View {
        VStack(spacing: 0) {
            Text(title).font(.headline).padding(.top, 14).accessibilityAddTraits(.isHeader)
            Form { content() }
                .formStyle(.grouped)
            HStack {
                Spacer()
                Button(T("Abbrechen")) { dismiss() }.keyboardShortcut(.cancelAction)
                Button(confirm) {
                    onConfirm()
                    dismiss()
                }
                .keyboardShortcut(.defaultAction)
            }
            .padding(14)
        }
        .frame(width: 540)
        .frame(minHeight: 300, idealHeight: 640)
    }
}

/// Free text date; below it shows how Kintree reads it ("um 1850", "12.3.1890" …).
struct DateField: View {
    let title: String
    @Binding var text: String

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            TextField(title, text: $text, prompt: Text(T("z. B. 12.3.1890, um 1850, vor 1900")))
            let preview = Self.preview(text)
            if !preview.isEmpty { Text(preview).font(.caption).foregroundStyle(.secondary).accessibilityLabel(preview) }
        }
    }

    static func preview(_ text: String) -> String {
        let t = text.trimmingCharacters(in: .whitespaces)
        guard !t.isEmpty, let d = try? Core.call("date_parse", ["text": t]) else { return "" }
        if d["date"].s("modifier") == "Text" { return T("Wird als Text gespeichert") }
        return "→ " + d.s("display")
    }
}

/// Place by title, with suggestions from the tree; a new title creates a place.
struct PlaceField: View {
    @Environment(Doc.self) private var doc
    let title: String
    @Binding var text: String
    @State private var showing = false
    @State private var picked = ""

    var body: some View {
        TextField(title, text: $text, prompt: Text(T("Ort wählen oder neu eingeben")))
            .onChange(of: text) { _, new in
                showing = !new.trimmingCharacters(in: .whitespaces).isEmpty && new != picked && !hits(new).isEmpty
            }
            .popover(isPresented: $showing, arrowEdge: .bottom) {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(hits(text), id: \.self) { l in
                        Button {
                            picked = l
                            text = l
                            showing = false
                        } label: {
                            Text(l).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 10).padding(.vertical, 5).contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                }
                .frame(minWidth: 260)
                .padding(.vertical, 4)
            }
    }

    private func hits(_ q: String) -> [String] {
        var seen = Set<String>()
        return doc.list("places", q).map { $0.s("label") }.filter { !$0.isEmpty && $0 != q && seen.insert($0).inserted }.prefix(10).map { $0 }
    }
}

private func parsedDate(_ text: String) -> Any {
    ((try? Core.call("date_parse", ["text": text]))?["date"].raw) ?? NSNull()
}

private func placeHandle(_ title: String) -> Any {
    if title.isEmpty { return NSNull() }
    return (try? Core.call("place_find_or_add", ["title": title]))?.raw ?? NSNull()
}

// MARK: - person

struct PersonEditor: View {
    @Environment(Doc.self) private var doc
    let handle: String
    @State private var f: [String: String] = [:]
    @State private var gender = "U"
    @State private var priv = false
    @State private var loaded = false
    @FocusState private var focusFirst: Bool

    var body: some View {
        let detail = doc.person(handle)
        EditSheet(title: T("Person bearbeiten"), confirm: T("Speichern"), onConfirm: { if let detail { save(detail) } }) {
            Section(T("Name")) {
                TextField(T("Vornamen"), text: bind("first")).focused($focusFirst)
                TextField(T("Rufname"), text: bind("call"))
                TextField(T("Präfix"), text: bind("prefix"))
                TextField(T("Nachname"), text: bind("surname"))
                TextField(T("Titel"), text: bind("title"))
                TextField(T("Namenszusatz"), text: bind("suffix"))
                TextField(T("Spitzname"), text: bind("nick"))
                Picker(T("Geschlecht"), selection: $gender) {
                    ForEach(doc.pick("genders"), id: \.self.str) { g in Text(g.s("label")).tag(g.s("value")) }
                }
            }
            Section(T("Geburt")) {
                DateField(title: T("Geboren am"), text: bind("birth_date"))
                PlaceField(title: T("Geburtsort"), text: bind("birth_place"))
            }
            Section(T("Tod")) {
                DateField(title: T("Gestorben am"), text: bind("death_date"))
                PlaceField(title: T("Sterbeort"), text: bind("death_place"))
            }
            Section {
                Toggle(isOn: $priv) {
                    Text(T("Privat"))
                    Text(T("Wird beim Export ausgelassen"))
                }
            }
        }
        .onAppear { if let detail { load(detail) } }
    }

    private func bind(_ k: String) -> Binding<String> { Binding(get: { f[k] ?? "" }, set: { f[k] = $0 }) }

    private func vital(_ detail: J, _ kind: String) -> J? {
        detail.a("events").first { $0.s("type") == kind && ["Primary", ""].contains($0.s("role")) }
    }

    private func primarySurname(_ name: J) -> J {
        let list = name.a("surnames")
        return list.first { $0.b("primary") } ?? list.first ?? J(nil)
    }

    private func load(_ detail: J) {
        guard !loaded else { return }
        loaded = true
        let p = detail["person"], n = p["name"], s = primarySurname(n)
        f = ["first": n.s("first"), "call": n.s("call"), "prefix": s.s("prefix"), "surname": s.s("value"),
             "title": n.s("title"), "suffix": n.s("suffix"), "nick": n.s("nick")]
        let b = vital(detail, "Birth"), d = vital(detail, "Death")
        f["birth_date"] = b?["date"].s("edit") ?? ""
        f["birth_place"] = b?.s("place_title") ?? ""
        f["death_date"] = d?["date"].s("edit") ?? ""
        f["death_place"] = d?.s("place_title") ?? ""
        gender = ["Male": "M", "Female": "F"][p.s("gender")] ?? "U"
        priv = p.b("private")
        DispatchQueue.main.async { focusFirst = true }
    }

    private func v(_ k: String) -> String { (f[k] ?? "").trimmingCharacters(in: .whitespaces) }

    private func save(_ detail: J) {
        guard var p = detail["person"].dict else { return }
        var n = (p["name"] as? [String: Any]) ?? [:]
        for k in ["first", "call", "title", "suffix", "nick"] { n[k] = v(k) }
        var list = (n["surnames"] as? [[String: Any]]) ?? []
        if let i = list.firstIndex(where: { ($0["primary"] as? Bool) == true }) ?? (list.isEmpty ? nil : 0) {
            list[i]["value"] = v("surname")
            list[i]["prefix"] = v("prefix")
        } else if !v("surname").isEmpty {
            list.append(["value": v("surname"), "prefix": v("prefix"), "primary": true, "derivation": "", "connector": ""])
        }
        n["surnames"] = list
        p["name"] = n
        p["gender"] = ["M": "Male", "F": "Female"][gender] ?? "Unknown"
        p["private"] = priv
        doc.run("update", ["kind": "people", "object": p])
        saveVital("Birth", vital(detail, "Birth"), v("birth_date"), v("birth_place"))
        saveVital("Death", vital(detail, "Death"), v("death_date"), v("death_place"))
    }

    /// Create, change or leave the birth / death event from the quick fields.
    private func saveVital(_ kind: String, _ existing: J?, _ date: String, _ place: String) {
        guard let e = existing else {
            if !date.isEmpty || !place.isEmpty { doc.run("event_add", ["owner": handle, "type": kind, "date": date, "place": place]) }
            return
        }
        if e["date"].s("edit") == date && e.s("place_title") == place { return }
        guard var o = e["object"].dict else { return }
        o["date"] = parsedDate(date)
        o["place"] = placeHandle(place)
        doc.run("update", ["kind": "events", "object": o])
    }
}

// MARK: - event

struct EventEditor: View {
    @Environment(Doc.self) private var doc
    var event: J?
    var owner: String?
    let family: Bool
    @State private var kind = ""
    @State private var date = ""
    @State private var place = ""
    @State private var desc = ""
    @State private var cause = ""
    @State private var priv = false
    @State private var loaded = false
    @FocusState private var focusDate: Bool

    init(event: J, family: Bool) { self.event = event; self.family = family }
    init(newFor owner: String, family: Bool) { self.owner = owner; self.family = family }

    var body: some View {
        let obj = event?["object"]
        let types = doc.pick("events").filter { $0.b("family") == family || $0.s("value") == (obj?.s("etype") ?? "") }
        EditSheet(title: event == nil ? T("Ereignis hinzufügen") : T("Ereignis bearbeiten"), confirm: event == nil ? T("Hinzufügen") : T("Speichern"), onConfirm: save) {
            Picker(T("Art"), selection: $kind) {
                ForEach(types, id: \.self.str) { t in Text(t.s("label")).tag(t.s("value")) }
            }
            DateField(title: T("Datum"), text: $date).focused($focusDate)
            PlaceField(title: T("Ort"), text: $place)
            TextField(T("Beschreibung"), text: $desc)
            if event != nil {
                TextField(T("Ursache"), text: $cause)
                Toggle(T("Privat"), isOn: $priv)
            }
        }
        .onAppear {
            guard !loaded else { return }
            loaded = true
            if let e = event, let o = obj {
                kind = o.s("etype")
                date = e["date"].s("edit")
                place = e.s("place_title")
                desc = o.s("description")
                cause = o.s("cause")
                priv = o.b("private")
            } else {
                kind = family ? "Marriage" : "Birth"
            }
            DispatchQueue.main.async { focusDate = true }
        }
    }

    private func save() {
        let (d, p, text) = (date.trimmingCharacters(in: .whitespaces), place.trimmingCharacters(in: .whitespaces), desc.trimmingCharacters(in: .whitespaces))
        if let e = event {
            guard var o = e["object"].dict else { return }
            o["etype"] = kind
            o["date"] = parsedDate(d)
            o["place"] = placeHandle(p)
            o["description"] = text
            o["cause"] = cause.trimmingCharacters(in: .whitespaces)
            o["private"] = priv
            doc.run("update", ["kind": "events", "object": o])
        } else if let owner {
            if let data = doc.run("event_add", ["owner": owner, "type": kind, "date": d, "place": p]), !text.isEmpty, var o = data["object"].dict {
                o["description"] = text
                doc.run("update", ["kind": "events", "object": o])
            }
        }
    }
}

// MARK: - export

struct ExportSheet: View {
    @State private var kind = "ged"
    @State private var excludePrivate = false
    @State private var protectLiving = true

    private let formats = [("ged", "GEDCOM (.ged)"), ("gramps", "Gramps (.gramps)"), ("gpkg", "Gramps-Paket mit Medien (.gpkg)"), ("xml", "Gramps XML (.gramps.xml)"), ("csv", "Tabelle (.csv)")]

    var body: some View {
        EditSheet(title: T("Exportieren"), confirm: T("Exportieren …"), onConfirm: {
            let (k, p, l) = (kind, excludePrivate, protectLiving)
            // the save panel opens once the sheet has gone
            DispatchQueue.main.async { Files.export(kind: k, excludePrivate: p, protectLiving: l) }
        }) {
            Picker(T("Format"), selection: $kind) {
                ForEach(formats, id: \.0) { Text(T($0.1)).tag($0.0) }
            }
            Toggle(T("Private Einträge weglassen"), isOn: $excludePrivate)
            Toggle(T("Lebende Personen schützen"), isOn: $protectLiving)
            Text(T("Gespeichert wird immer der ganze Stammbaum; die Filter gelten nur für den Export.")).font(.caption).foregroundStyle(.secondary)
        }
        .frame(idealHeight: 320)
    }
}
