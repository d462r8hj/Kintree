// Tools: statistics, relationship calculator, duplicates, unused entries, birth-year estimates, maintenance.
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using static Kintree.Ui;

namespace Kintree;

public sealed class ToolsPage : UserControl, IPage
{
    readonly MainWindow _w;
    readonly StackPanel _page = Col(8);
    readonly StackPanel _stats = Col(4);
    readonly StackPanel _dupResult = Col(6);
    readonly StackPanel _unusedResult = Col(6);
    readonly StackPanel _estResult = Col(6);
    readonly TextBlock _relResult = Text("");
    readonly StackPanel _relPath = Col(4);
    string? _a, _b;

    public ToolsPage(MainWindow w)
    {
        _w = w;
        _page.Padding = new Thickness(32, 20, 32, 32);
        _page.MaxWidth = 900;
        _page.HorizontalAlignment = HorizontalAlignment.Left;
        var title = Text(T("Werkzeuge"), "TitleTextBlockStyle");
        AutomationProperties.SetHeadingLevel(title, AutomationHeadingLevel.Level1);
        _page.Children.Add(title);

        _page.Children.Add(Heading(T("Überblick")));
        _page.Children.Add(Card(_stats));

        _page.Children.Add(Heading(T("Verwandtschaft berechnen")));
        var pa = Editors.PersonField(T("Erste Person"), h => _a = h);
        var pb = Editors.PersonField(T("Zweite Person"), h => _b = h);
        var calc = Ui.Button(T("Berechnen"), Relationship, Glyph.Link, accent: true);
        var g = new Grid { ColumnSpacing = 12 };
        g.ColumnDefinitions.Add(new ColumnDefinition());
        g.ColumnDefinitions.Add(new ColumnDefinition());
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        Grid.SetColumn(pb, 1);
        Grid.SetColumn(calc, 2);
        calc.VerticalAlignment = VerticalAlignment.Bottom;
        g.Children.Add(pa);
        g.Children.Add(pb);
        g.Children.Add(calc);
        _relResult.Style = Sty("BodyStrongTextBlockStyle");
        AutomationProperties.SetLiveSetting(_relResult, AutomationLiveSetting.Polite);
        _page.Children.Add(Card(Col(12, g, _relResult, _relPath)));

        _page.Children.Add(Heading(T("Mögliche Dubletten")));
        _page.Children.Add(Card(Col(12,
            Caption(T("Sucht Personen mit ähnlichem Namen und passenden Lebensdaten. Beim Zusammenführen bleibt die erste Person erhalten und übernimmt Ereignisse, Familien und Notizen der zweiten.")),
            Ui.Button(T("Dubletten suchen"), FindDuplicates, Glyph.Search), _dupResult)));

        _page.Children.Add(Heading(T("Ungenutzte Einträge")));
        _page.Children.Add(Card(Col(12,
            Caption(T("Orte, Quellen, Notizen, Ereignisse und Familien, auf die nichts mehr verweist.")),
            Ui.Button(T("Prüfen"), FindUnused, Glyph.Search), _unusedResult)));

        _page.Children.Add(Heading(T("Geburtsjahre schätzen")));
        _page.Children.Add(Card(Col(12,
            Caption(T("Schlägt für Personen ohne Geburtsdatum ein geschätztes Jahr vor – aus Eltern, Kindern, Partnern und Ereignissen.")),
            Ui.Button(T("Vorschläge anzeigen"), Estimate, Glyph.Calendar), _estResult)));

        _page.Children.Add(Heading(T("Pflege")));
        _page.Children.Add(Card(Row(8,
            Ui.Button(T("IDs neu nummerieren"), () => { Doc.Do("reorder_ids"); _w.Say(T("IDs neu nummeriert")); }),
            Ui.Button(T("Ereignisse chronologisch sortieren"), () => { Doc.Do("sort_events"); _w.Say(T("Ereignisse sortiert")); }))));

        Content = new ScrollViewer { Content = _page, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
        Refresh();
    }

    static string Tf(string de, params object[] a) => I18n.Tf(de, a);

    public void Refresh()
    {
        _stats.Children.Clear();
        var grid = new VariableSizedWrapGrid { Orientation = Orientation.Horizontal, ItemWidth = 160, ItemHeight = 64 };
        foreach (var (kind, label) in new[] { ("people", "Personen"), ("families", "Familien"), ("events", "Ereignisse"), ("places", "Orte"), ("sources", "Quellen"), ("citations", "Fundstellen"), ("notes", "Notizen"), ("media", "Medien"), ("repositories", "Archive") })
        {
            var n = Doc.Count(kind);
            var cell = Col(0, Text(n.ToString("N0"), "SubtitleTextBlockStyle"), Caption(T(label)));
            AutomationProperties.SetName(cell, $"{T(label)}: {n}");
            grid.Children.Add(cell);
        }
        _stats.Children.Add(grid);
        if (Doc.Path.Length > 0) _stats.Children.Add(Caption(Doc.Path));
    }

    void Relationship()
    {
        _relPath.Children.Clear();
        if (_a == null || _b == null) { _relResult.Text = T("Bitte zwei Personen wählen."); return; }
        try
        {
            var r = Core.Obj("relationship", new { a = _a, b = _b });
            _relResult.Text = r.S("text");
            var path = r.A("path").Items().ToList();
            if (path.Count > 1)
            {
                _relPath.Children.Add(Caption(T("Verbindung:")));
                _relPath.Children.Add(Text(string.Join("  →  ", path.Select(p => p.S("name"))), secondary: true));
            }
        }
        catch (CoreException e) { _relResult.Text = e.Message; }
    }

    void FindDuplicates()
    {
        _dupResult.Children.Clear();
        var pairs = Core.Array("duplicates").Items().ToList();
        if (pairs.Count == 0) { _dupResult.Children.Add(Text(T("Keine möglichen Dubletten gefunden."))); return; }
        _dupResult.Children.Add(Caption(Tf("{} mögliche Dubletten", pairs.Count)));
        foreach (var p in pairs.Take(100))
        {
            var a = p["a"]!; var b = p["b"]!;
            var row = new Grid { ColumnSpacing = 12 };
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            var text = Col(0, Text($"{a.S("name")} ({a.S("lifespan")})  ↔  {b.S("name")} ({b.S("lifespan")})"), Caption(Tf("Übereinstimmung {} %", p.L("score"))));
            var keep = a.S("handle"); var other = b.S("handle");
            var merge = Ui.Button(T("Zusammenführen"), () => _ = MergeAsync(keep, other, a.S("name")), Glyph.Link);
            Grid.SetColumn(merge, 1);
            row.Children.Add(text);
            row.Children.Add(merge);
            _dupResult.Children.Add(row);
        }
    }

    async Task MergeAsync(string keep, string other, string name)
    {
        var r = await Ask(XamlRoot, T("Personen zusammenführen?"), Tf("Die zweite Person wird in „{}“ übernommen und dann entfernt. Mit Strg+Z lässt sich das rückgängig machen.", name), T("Zusammenführen"));
        if (r != ContentDialogResult.Primary) return;
        Doc.Do("merge", new { keep, other });
        FindDuplicates();
    }

    void FindUnused()
    {
        _unusedResult.Children.Clear();
        var u = Core.Obj("unused");
        var total = u.L("total");
        if (total == 0) { _unusedResult.Children.Add(Text(T("Alles wird verwendet."))); return; }
        var parts = new[] { ("events", "Ereignisse"), ("places", "Orte"), ("sources", "Quellen"), ("citations", "Fundstellen"), ("notes", "Notizen"), ("media", "Medien"), ("repositories", "Archive"), ("families", "Familien") }
            .Select(k => (k.Item2, u.A(k.Item1).Count)).Where(x => x.Count > 0).Select(x => $"{T(x.Item1)}: {x.Count}");
        _unusedResult.Children.Add(Text(Tf("{} ungenutzte Einträge – {}", total, string.Join(", ", parts))));
        _unusedResult.Children.Add(Ui.Button(T("Ungenutzte entfernen"), () => _ = RemoveUnusedAsync(total), Glyph.Delete));
    }

    async Task RemoveUnusedAsync(long total)
    {
        var r = await Ask(XamlRoot, T("Ungenutzte Einträge entfernen?"), Tf("{} Einträge werden entfernt. Mit Strg+Z lässt sich das rückgängig machen.", total), T("Entfernen"));
        if (r != ContentDialogResult.Primary) return;
        Doc.Do("remove_unused");
        FindUnused();
    }

    void Estimate()
    {
        _estResult.Children.Clear();
        var list = Core.Array("estimate_births").Items().ToList();
        if (list.Count == 0) { _estResult.Children.Add(Text(T("Keine Vorschläge – alle Personen haben ein Geburtsdatum oder es fehlen Anhaltspunkte."))); return; }
        foreach (var e in list.Take(200))
            _estResult.Children.Add(Text($"{e["person"].S("name")}: {T("um")} {e.L("year")} – {e.S("reason")}"));
        _estResult.Children.Add(Ui.Button(Tf("Alle {} übernehmen", list.Count), () => { Doc.Do("apply_estimates"); _w.Say(T("Geschätzte Geburtsjahre eingetragen")); _estResult.Children.Clear(); }, Glyph.Check, accent: true));
    }
}
