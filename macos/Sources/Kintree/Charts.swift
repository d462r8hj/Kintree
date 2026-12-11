// Pedigree chart (boxes are buttons, lines drawn behind them) and the descendants tree.
import SwiftUI

struct PedigreeView: View {
    @Environment(Doc.self) private var doc
    @State private var gens = Prefs.generations
    @State private var zoom: CGFloat = 1
    @State private var pinchStart: CGFloat?

    private let boxW: CGFloat = 220, boxH: CGFloat = 58, gapX: CGFloat = 56, gapY: CGFloat = 12

    var body: some View {
        let _ = doc.revision
        let centre = doc.selected ?? doc.home
        let data = centre.flatMap { try? Core.call("pedigree", ["handle": $0, "generations": gens]) }
        let nodes = Dictionary((data?.a("nodes") ?? []).map { ($0.n("n"), $0) }, uniquingKeysWith: { a, _ in a })
        let rootName = nodes[1]?.s("name") ?? ""
        GeometryReader { geo in
            ScrollView([.horizontal, .vertical]) {
                chart(nodes)
                    .padding(24)
            }
            .onChange(of: geo.size.width, initial: true) { _, w in fit(w, nodes) }
            .onChange(of: gens) { _, _ in fit(geo.size.width, nodes) }
        }
        .gesture(MagnifyGesture()
            .onChanged { v in
                if pinchStart == nil { pinchStart = zoom }
                zoom = min(1.8, max(0.6, (pinchStart ?? 1) * v.magnification))
            }
            .onEnded { _ in pinchStart = nil })
        .navigationTitle(rootName.isEmpty ? T("Ahnentafel") : Tf("Vorfahren von {}", rootName))
        .navigationSubtitle(Tf("{} Generationen", gens))
        .toolbar {
            Picker(T("Generationen"), selection: $gens) {
                ForEach(3...6, id: \.self) { Text(Tf("{} Generationen", $0)).tag($0) }
            }
            .onChange(of: gens) { _, g in Prefs.generations = g }
            Button { if let h = doc.home { doc.selected = h; doc.revision += 1 } } label: { Label(T("Hauptperson"), systemImage: "house") }.help(T("Hauptperson"))
            Button { if let c = centre { doc.openPerson(c) } } label: { Label(T("Personenseite öffnen"), systemImage: "person.crop.circle") }.help(T("Personenseite öffnen"))
            Button { zoom = max(0.6, zoom * 0.8) } label: { Label(T("Verkleinern"), systemImage: "minus.magnifyingglass") }
                .keyboardShortcut("-").help(T("Verkleinern"))
            Button { zoom = min(1.8, zoom * 1.25) } label: { Label(T("Vergrößern"), systemImage: "plus.magnifyingglass") }
                .keyboardShortcut("+").help(T("Vergrößern"))
        }
    }

    private func fit(_ width: CGFloat, _ nodes: [Int: J]) {
        let g = CGFloat((nodes.values.map { $0.n("generation") }.max() ?? 0) + 1)
        guard width > 100 else { return }
        zoom = min(1.0, max(0.8, (width - 48) / (g * (boxW + gapX))))
    }

    private func chart(_ nodes: [Int: J]) -> some View {
        let bw = boxW * zoom, gx = gapX * zoom, gy = gapY * zoom, bh = boxH
        let maxGen = nodes.values.map { $0.n("generation") }.max() ?? 0
        let height = CGFloat(1 << maxGen) * (bh + gy)
        let width = CGFloat(maxGen + 1) * (bw + gx)
        func pos(_ n: Int, _ gen: Int) -> CGPoint {
            let index = n - (1 << gen)
            let band = height / CGFloat(1 << gen)
            return CGPoint(x: CGFloat(gen) * (bw + gx), y: CGFloat(index) * band + band / 2 - bh / 2)
        }
        let sorted = nodes.keys.sorted()
        return ZStack(alignment: .topLeading) {
            Path { p in
                for n in sorted {
                    let node = nodes[n]!
                    let gen = node.n("generation")
                    let a = pos(n, gen)
                    for parent in [n * 2, n * 2 + 1] where nodes[parent] != nil {
                        let b = pos(parent, gen + 1)
                        let mid = a.x + bw + gx / 2
                        p.move(to: CGPoint(x: a.x + bw, y: a.y + bh / 2))
                        p.addLine(to: CGPoint(x: mid, y: a.y + bh / 2))
                        p.addLine(to: CGPoint(x: mid, y: b.y + bh / 2))
                        p.addLine(to: CGPoint(x: b.x, y: b.y + bh / 2))
                    }
                }
            }
            .stroke(Color.secondary.opacity(0.5), lineWidth: 1.5)
            .accessibilityHidden(true)
            ForEach(sorted, id: \.self) { n in
                let node = nodes[n]!
                let p = pos(n, node.n("generation"))
                PedigreeBox(person: node, root: n == 1, role: role(n), width: bw, height: bh)
                    .offset(x: p.x, y: p.y)
            }
        }
        .frame(width: width, height: max(height, bh), alignment: .topLeading)
    }

    private func role(_ n: Int) -> String {
        if n == 1 { return "" }
        let gen = Int.bitWidth - 1 - n.leadingZeroBitCount
        let female = n % 2 == 1
        switch gen {
        case 1: return T(female ? "Mutter" : "Vater")
        case 2: return T(female ? "Großmutter" : "Großvater")
        case 3: return T(female ? "Urgroßmutter" : "Urgroßvater")
        default: return Tf("Vorfahr in Generation {}", gen)
        }
    }
}

struct PedigreeBox: View {
    @Environment(Doc.self) private var doc
    let person: J
    let root: Bool
    let role: String
    let width: CGFloat
    let height: CGFloat

    var body: some View {
        let h = person.s("handle")
        HStack(spacing: 10) {
            RoundedRectangle(cornerRadius: 2).fill(genderColor(person.s("gender"))).frame(width: 4)
            VStack(alignment: .leading, spacing: 1) {
                Text(person.s("name")).font(.headline).lineLimit(1)
                if !person.s("lifespan").isEmpty { Text(person.s("lifespan")).font(.caption).lineLimit(1).foregroundStyle(root ? Color.white.opacity(0.85) : .secondary) }
            }
            Spacer(minLength: 0)
        }
        .padding(.vertical, 8)
        .padding(.trailing, 8)
        .padding(.leading, 6)
        .frame(width: width, height: height)
        .foregroundStyle(root ? Color.white : Color.primary)
        .background(RoundedRectangle(cornerRadius: 8).fill(root ? Color.accentColor : Color(nsColor: .controlBackgroundColor)))
        .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Color.secondary.opacity(root ? 0 : 0.25)))
        .contentShape(Rectangle())
        .onTapGesture(count: 2) { doc.openPerson(h) }
        .onTapGesture { if doc.selected != h { doc.selected = h; doc.revision += 1 } }
        .contextMenu {
            Button(T("In die Mitte holen")) { doc.selected = h; doc.revision += 1 }
            Button(T("Personenseite öffnen")) { doc.openPerson(h) }
        }
        .help(root ? T("Doppelklick: Personenseite öffnen") : T("Klick: in die Mitte holen · Doppelklick: Personenseite"))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(dots([role, person.s("name"), person.s("lifespan")]).replacingOccurrences(of: " · ", with: ", "))
        .accessibilityAddTraits(.isButton)
        .accessibilityAction { doc.selected = h; doc.revision += 1 }
        .accessibilityAction(named: T("Personenseite öffnen")) { doc.openPerson(h) }
    }
}

struct DescendantsView: View {
    @Environment(Doc.self) private var doc

    var body: some View {
        let _ = doc.revision
        let h = doc.selected ?? doc.home
        let data = h.flatMap { try? Core.call("descendants", ["handle": $0, "generations": 8]) }
        ScrollView {
            VStack(alignment: .leading, spacing: 4) {
                Text(T("Eintrag wählen, um die Personenseite zu öffnen.")).font(.caption).foregroundStyle(.secondary)
                if let data { DescendantNode(person: data, depth: 0) }
            }
            .frame(maxWidth: 900, alignment: .leading)
            .padding(24)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .navigationTitle(data.map { Tf("Nachkommen von {}", $0.s("name")) } ?? T("Nachkommen"))
    }
}

struct DescendantNode: View {
    @Environment(Doc.self) private var doc
    let person: J
    let depth: Int

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Button { doc.openPerson(person.s("handle")) } label: {
                HStack(spacing: 6) {
                    Circle().fill(genderColor(person.s("gender"))).frame(width: 8, height: 8)
                    Text(nameLife(person)).font(.headline)
                }
            }
            .buttonStyle(.plain)
            .help(T("Personenseite öffnen"))
            ForEach(Array(person.a("families").enumerated()), id: \.offset) { _, fam in
                let kids = fam.a("children")
                if !kids.isEmpty || fam["spouse"].isObject {
                    FamilyDisclosure(fam: fam, kids: kids, depth: depth)
                        .padding(.leading, 18)
                }
            }
        }
    }
}

struct FamilyDisclosure: View {
    let fam: J
    let kids: [J]
    let depth: Int
    @State private var open: Bool

    init(fam: J, kids: [J], depth: Int) {
        self.fam = fam
        self.kids = kids
        self.depth = depth
        _open = State(initialValue: depth < 2)
    }

    var body: some View {
        DisclosureGroup(isExpanded: $open) {
            VStack(alignment: .leading, spacing: 2) {
                if kids.isEmpty { Text(T("Keine Kinder eingetragen.")).font(.caption).foregroundStyle(.secondary) }
                ForEach(Array(kids.enumerated()), id: \.offset) { _, k in DescendantNode(person: k, depth: depth + 1) }
            }
            .padding(.leading, 8)
        } label: {
            Text(fam["spouse"].isObject ? Tf("mit {}", nameLife(fam["spouse"])) : T("Partner unbekannt")).foregroundStyle(.secondary)
        }
    }
}
