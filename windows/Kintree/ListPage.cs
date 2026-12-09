// Lists of families, events, places, sources, notes and repositories: list with filter on the left,
// a form for the chosen entry on the right (changes are applied with "Übernehmen").
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using static Kintree.Ui;

namespace Kintree;

public sealed class ListPage : UserControl, IPage
{
    readonly MainWindow _w;
    readonly string _kind;
    readonly TextBox _filter = new();
    readonly TextBlock _count = Caption("");
    readonly ListView _list = new() { SelectionMode = ListViewSelectionMode.Single };
    readonly ScrollViewer _detail = new() { VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
    readonly Grid _root = new();
    List<Entry> _all = new();
    string? _selected;
    bool _updating;

    sealed record Entry(string Handle, string Label, string Sub, JsonNode Data)
    {
        public override string ToString() => Sub.Length > 0 ? $"{Label}, {Sub}" : Label;
    }

    static readonly Dictionary<string, (string Title, string Singular, string Glyph)> Kinds = new()
    {
        ["families"] = ("Familien", "Familie", Glyph.Family),
        ["events"] = ("Ereignisse", "Ereignis", Glyph.Calendar),
        ["places"] = ("Orte", "Ort", Glyph.Place),
        ["sources"] = ("Quellen", "Quelle", Glyph.Source),
        ["notes"] = ("Notizen", "Notiz", Glyph.Note),
        ["repositories"] = ("Archive", "Archiv", Glyph.Repository),
    };

    public ListPage(MainWindow w, string kind)
    {
        _w = w;
        _kind = kind;
        var (title, singular, _) = Kinds[kind];
        _filter.PlaceholderText = T("Liste filtern");
        AutomationProperties.SetName(_filter, T("Liste filtern"));
        _filter.TextChanged += (_, _) => Fill();
        AutomationProperties.SetName(_list, T(title));
        _list.ItemTemplate = (DataTemplate)Microsoft.UI.Xaml.Markup.XamlReader.Load("""
            <DataTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
              <StackPanel Padding="0,6" Spacing="1">
                <TextBlock Text="{Binding Label}" Style="{StaticResource BodyStrongTextBlockStyle}" TextWrapping="NoWrap" TextTrimming="CharacterEllipsis"/>
                <TextBlock Text="{Binding Sub}" Style="{StaticResource CaptionTextBlockStyle}" Foreground="{ThemeResource TextFillColorSecondaryBrush}" TextWrapping="NoWrap" TextTrimming="CharacterEllipsis"/>
              </StackPanel>
            </DataTemplate>
            """);
        _list.SelectionChanged += (_, _) =>
        {
            if (_updating || _list.SelectedItem is not Entry e) return;
            _selected = e.Handle;
            ShowDetail();
        };

        var heading = Text(T(title), "SubtitleTextBlockStyle");
        AutomationProperties.SetHeadingLevel(heading, AutomationHeadingLevel.Level1);
        _count.VerticalAlignment = VerticalAlignment.Bottom;
        _count.Margin = new Thickness(0, 0, 0, 3);
        var head = new Grid();
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        head.Children.Add(Row(8, heading, _count));
        if (CanAdd)
        {
            var add = IconButton(Glyph.Add, Tf("{} hinzufügen", T(singular)) + " (" + (I18n.English ? "Ctrl+Shift+N" : "Strg+Umschalt+N") + ")", () => AddNew());
            Grid.SetColumn(add, 1);
            head.Children.Add(add);
        }
        var left = new Grid { RowSpacing = 8, Padding = new Thickness(16, 12, 8, 0) };
        left.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        left.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        left.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        Grid.SetRow(_filter, 1);
        Grid.SetRow(_list, 2);
        left.Children.Add(head);
        left.Children.Add(_filter);
        left.Children.Add(_list);

        _root.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(340) });
        _root.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        Grid.SetColumn(_detail, 1);
        _root.Children.Add(left);
        _root.Children.Add(_detail);
        _root.SizeChanged += (_, e) => _root.ColumnDefinitions[0].Width = new GridLength(e.NewSize.Width < 760 ? Math.Max(220, e.NewSize.Width * 0.42) : 340);
        Content = _root;
        Refresh();
    }

    bool CanAdd => _kind is "places" or "sources" or "notes" or "repositories";
    static string Tf(string de, params object[] a) => I18n.Tf(de, a);

    public void Refresh()
    {
        _all = Doc.List(_kind).Items().Select(o => new Entry(o.S("handle"), Label(o), Sub(o), o)).ToList();
        Fill();
        ShowDetail();
    }

    string Label(JsonNode o)
    {
        var l = o.S("label");
        if (l.Length > 0) return l;
        return _kind switch { "notes" => T("(leere Notiz)"), "families" => T("Familie"), _ => o.S("id") };
    }

    string Sub(JsonNode o) => _kind switch
    {
        "places" => string.Join(" · ", new[] { Doc.Label(Doc.Types.A("places"), o.S("ptype")), o.S("id") }.Where(x => x.Length > 0)),
        "notes" => string.Join(" · ", new[] { Doc.Label(Doc.Types.A("notes"), o.S("ntype")), o.S("id") }.Where(x => x.Length > 0)),
        "sources" => string.Join(" · ", new[] { o.S("author"), o.S("id") }.Where(x => x.Length > 0)),
        "families" => string.Join(" · ", new[] { Doc.Label(Doc.Types.A("family_relations"), o.S("rel_type")), I18n.Tf("{} Kinder", o.A("children").Count), o.S("id") }.Where(x => x.Length > 0)),
        "events" => string.Join(" · ", new[] { o.S("id") }.Where(x => x.Length > 0)),
        _ => o.S("id"),
    };

    void Fill()
    {
        var q = _filter.Text.Trim();
        var shown = q.Length == 0 ? _all : _all.Where(e => e.Label.Contains(q, StringComparison.CurrentCultureIgnoreCase) || e.Sub.Contains(q, StringComparison.CurrentCultureIgnoreCase)).ToList();
        _updating = true;
        _list.ItemsSource = shown;
        _list.SelectedItem = shown.FirstOrDefault(e => e.Handle == _selected);
        _updating = false;
        _count.Text = q.Length == 0 ? $"{_all.Count}" : Tf("{} von {}", shown.Count, _all.Count);
    }

    // ---------- form ----------

    readonly Dictionary<string, Func<JsonNode?>> _read = new();

    void ShowDetail()
    {
        _read.Clear();
        JsonObject? o = null;
        if (_selected != null)
        {
            try { o = Core.Obj("get", new { kind = _kind, handle = _selected }); }
            catch { _selected = null; }
        }
        if (o == null)
        {
            var (title, singular, glyph) = Kinds[_kind];
            _detail.Content = _all.Count == 0
                ? Empty(glyph, Tf("Noch keine {}", T(title)), CanAdd ? Tf("Mit + oder Strg+Umschalt+N legst du einen neuen Eintrag an.") : T("Einträge entstehen beim Bearbeiten von Personen."))
                : Empty(glyph, Tf("{} wählen", T(singular)), T("Wähle links einen Eintrag, um ihn anzusehen und zu bearbeiten."));
            return;
        }
        var page = Col(12);
        page.Padding = new Thickness(24, 16, 24, 32);
        page.MaxWidth = 720;
        page.HorizontalAlignment = HorizontalAlignment.Left;
        var head = Text(o.S("label").Length > 0 ? o.S("label") : Label(o), "TitleTextBlockStyle");
        AutomationProperties.SetHeadingLevel(head, AutomationHeadingLevel.Level1);
        page.Children.Add(head);
        page.Children.Add(Caption(o.S("id")));

        switch (_kind)
        {
            case "places":
                page.Children.Add(TextIn("name", T("Name"), o));
                page.Children.Add(ChoiceIn("ptype", T("Art"), Doc.Types.A("places"), o));
                page.Children.Add(TextIn("title", T("Vollständiger Titel (leer: aus Name und übergeordnetem Ort)"), o));
                var coords = new Grid { ColumnSpacing = 12 };
                coords.ColumnDefinitions.Add(new ColumnDefinition());
                coords.ColumnDefinitions.Add(new ColumnDefinition());
                var lat = TextIn("lat", T("Breite"), o);
                var lon = TextIn("long", T("Länge"), o);
                Grid.SetColumn(lon, 1);
                coords.Children.Add(lat);
                coords.Children.Add(lon);
                page.Children.Add(coords);
                break;
            case "sources":
                page.Children.Add(TextIn("title", T("Titel"), o));
                page.Children.Add(TextIn("author", T("Autor"), o));
                page.Children.Add(TextIn("pubinfo", T("Veröffentlichung"), o));
                page.Children.Add(TextIn("abbrev", T("Kürzel"), o));
                break;
            case "notes":
                page.Children.Add(ChoiceIn("ntype", T("Art"), Doc.Types.A("notes"), o));
                page.Children.Add(TextIn("text", T("Text"), o, multiline: true));
                break;
            case "repositories":
                page.Children.Add(TextIn("name", T("Name"), o));
                page.Children.Add(TextIn("rtype", T("Art"), o));
                break;
            case "events":
                page.Children.Add(Text(Doc.Label(Doc.Types.A("events"), o.S("etype")), "BodyStrongTextBlockStyle"));
                page.Children.Add(TextIn("description", T("Beschreibung"), o));
                page.Children.Add(Caption(T("Datum, Ort und Art bearbeitest du über „Ereignis bearbeiten“.")));
                page.Children.Add(Ui.Button(T("Ereignis bearbeiten …"), () => _ = EditEventAsync(o), Glyph.Edit));
                break;
            case "families":
                page.Children.Add(ChoiceIn("rel_type", T("Beziehung"), Doc.Types.A("family_relations"), o));
                foreach (var (key, role) in new[] { ("father", "Vater"), ("mother", "Mutter") })
                {
                    var h = o.S(key);
                    if (h.Length > 0) page.Children.Add(PersonLink(h, T(role)));
                }
                var kids = o.A("children").Items().ToList();
                if (kids.Count > 0)
                {
                    page.Children.Add(Heading(Tf("Kinder ({})", kids.Count)));
                    foreach (var k in kids) page.Children.Add(PersonLink(k.S("hlink"), null));
                }
                break;
        }
        var priv = new ToggleSwitch { Header = T("Privat"), IsOn = o.B("private"), OnContent = T("Wird beim Export ausgelassen"), OffContent = T("Wird exportiert") };
        _read["private"] = () => JsonValue.Create(priv.IsOn);
        page.Children.Add(priv);

        var apply = Ui.Button(T("Übernehmen"), () => Apply(o), Glyph.Check, accent: true);
        var delete = Ui.Button(T("Löschen"), () => Delete(), Glyph.Delete);
        page.Children.Add(Row(8, apply, delete));
        _detail.Content = page;
    }

    TextBox TextIn(string key, string header, JsonObject o, bool multiline = false)
    {
        var b = Field(header, o.S(key), multiline);
        if (multiline) b.MinHeight = 220;
        _read[key] = () => JsonValue.Create(b.Text);
        return b;
    }

    ComboBox ChoiceIn(string key, string header, JsonArray options, JsonObject o)
    {
        var c = Choice(header, options, o.S(key));
        _read[key] = () => JsonValue.Create(c.SelectedValue as string ?? o.S(key));
        return c;
    }

    Button PersonLink(string handle, string? role)
    {
        var p = Doc.Person(handle)?["summary"];
        var name = p?.S("name") ?? handle;
        var label = role == null ? name : $"{role}: {name}";
        if (p?.S("lifespan") is { Length: > 0 } life) label += $" ({life})";
        var b = Ui.Button(label, () => _w.OpenPerson(handle), Glyph.Person);
        b.HorizontalAlignment = HorizontalAlignment.Left;
        return b;
    }

    void Apply(JsonObject original)
    {
        var o = (JsonObject)original.DeepClone();
        foreach (var (key, read) in _read) o[key] = read();
        o.Remove("label");
        if (Doc.Do("update", new { kind = _kind, @object = o }) != null) _w.Say(T("Übernommen"));
    }

    async Task EditEventAsync(JsonObject o)
    {
        var ev = Core.Obj("event", new { handle = o.S("handle") });
        var family = Doc.Types.A("events").Items().FirstOrDefault(t => t.S("value") == o.S("etype")).B("family");
        await Editors.EditEventAsync(XamlRoot, ev, family);
    }

    public bool Edit()
    {
        if (_selected == null) return false;
        _detail.Focus(FocusState.Keyboard);
        return true;
    }

    public bool Delete()
    {
        if (_selected == null) return false;
        _ = DeleteAsync(_selected);
        return true;
    }

    async Task DeleteAsync(string handle)
    {
        var label = _all.FirstOrDefault(e => e.Handle == handle)?.Label ?? "";
        var r = await Ask(XamlRoot, T("Eintrag löschen?"), Tf("„{}“ wird gelöscht und überall entfernt, wo er verwendet wird. Mit Strg+Z lässt sich das rückgängig machen.", label), T("Löschen"));
        if (r != ContentDialogResult.Primary) return;
        Doc.Do("delete", new { kind = _kind, handle });
        _selected = null;
        Refresh();
    }

    public bool AddNew()
    {
        if (!CanAdd) return false;
        _ = AddAsync();
        return true;
    }

    async Task AddAsync()
    {
        var (_, singular, _) = Kinds[_kind];
        var header = _kind switch { "notes" => T("Text"), "sources" => T("Titel"), _ => T("Name") };
        var text = await Prompt(XamlRoot, Tf("{} hinzufügen", T(singular)), header, T("Hinzufügen"), multiline: _kind == "notes");
        if (string.IsNullOrWhiteSpace(text)) return;
        var o = Doc.Do("add", new { kind = _kind, text = text.Trim() });
        if (o != null)
        {
            _selected = o.S("handle");
            Refresh();
        }
    }
}
