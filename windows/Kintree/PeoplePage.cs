// People: list with filter on the left, the person page on the right (list/details pattern);
// one pane at a time when the window is narrow.
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using static Kintree.Ui;

namespace Kintree;

/// One row of the people list.
public sealed class PersonRow
{
    public PersonRow(JsonNode s)
    {
        Handle = s.S("handle");
        Name = s.S("name");
        var parts = new List<string>();
        if (s.S("lifespan").Length > 0) parts.Add(s.S("lifespan"));
        if (s.S("birth_place").Length > 0) parts.Add(s.S("birth_place"));
        Details = string.Join(" · ", parts);
        var words = Name.Split(' ', StringSplitOptions.RemoveEmptyEntries);
        Initials = (words.Length == 0 ? "?" : words.Length == 1 ? words[0][..1] : words[0][..1] + words[^1][..1]).ToUpperInvariant();
        AvatarBrush = new SolidColorBrush(ParseColor(s.S("gender") switch { "M" => "#4A7FB0", "F" => "#B0577A", _ => "#7A7F87" }));
        HomeVisibility = s.B("home") ? Visibility.Visible : Visibility.Collapsed;
        Home = s.B("home");
    }
    public string Handle { get; }
    public string Name { get; }
    public string Details { get; }
    public string Initials { get; }
    public Brush AvatarBrush { get; }
    public Visibility HomeVisibility { get; }
    bool Home { get; }
    /// What screen readers say for the row.
    public override string ToString() => string.Join(", ", new[] { Name, Details, Home ? T("Hauptperson") : "" }.Where(x => x.Length > 0));
}

public sealed class PeoplePage : UserControl, IPage
{
    readonly MainWindow _w;
    readonly Grid _root = new();
    readonly Grid _listPane = new() { RowSpacing = 8, Padding = new Thickness(16, 12, 8, 0) };
    readonly Grid _detailPane = new();
    readonly TextBox _filter = new();
    readonly TextBlock _count = Caption("");
    readonly ListView _list = new() { SelectionMode = ListViewSelectionMode.Single };
    readonly ScrollViewer _detail = new() { VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
    readonly CommandBar _bar = new() { DefaultLabelPosition = CommandBarDefaultLabelPosition.Right, HorizontalAlignment = HorizontalAlignment.Left };
    readonly Button _back;
    List<PersonRow> _rows = new();
    bool _updating;
    bool _narrow;
    bool _showDetailNarrow;

    public PeoplePage(MainWindow w)
    {
        _w = w;
        _filter.PlaceholderText = T("Liste filtern");
        AutomationProperties.SetName(_filter, T("Liste filtern"));
        _filter.TextChanged += (_, _) => Fill();
        _list.ItemTemplate = RowTemplate();
        AutomationProperties.SetName(_list, T("Personen"));
        _list.SelectionChanged += (_, _) =>
        {
            if (_updating || _list.SelectedItem is not PersonRow r) return;
            Doc.Select(r.Handle);
            _showDetailNarrow = true;
            Layout();
            ShowDetail();
        };
        _list.KeyDown += (_, e) => { if (e.Key == Windows.System.VirtualKey.Enter) { _ = Edit(); e.Handled = true; } };

        var head = Row(8, Text(T("Personen"), "SubtitleTextBlockStyle"), _count);
        _count.VerticalAlignment = VerticalAlignment.Bottom;
        _count.Margin = new Thickness(0, 0, 0, 3);
        _listPane.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        _listPane.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        _listPane.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        Grid.SetRow(_filter, 1);
        Grid.SetRow(_list, 2);
        _listPane.Children.Add(head);
        _listPane.Children.Add(_filter);
        _listPane.Children.Add(_list);

        _back = IconButton(Glyph.Back, T("Zurück zur Liste"), () => { _showDetailNarrow = false; Layout(); });
        _back.VerticalAlignment = VerticalAlignment.Center;
        var top = new Grid { Padding = new Thickness(16, 8, 16, 0) };
        top.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        top.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        Grid.SetColumn(_bar, 1);
        top.Children.Add(_back);
        top.Children.Add(_bar);
        _detailPane.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        _detailPane.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        Grid.SetRow(_detail, 1);
        _detailPane.Children.Add(top);
        _detailPane.Children.Add(_detail);

        _root.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(340) });
        _root.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        Grid.SetColumn(_detailPane, 1);
        _root.Children.Add(_listPane);
        _root.Children.Add(_detailPane);
        _root.SizeChanged += (_, e) => { var n = e.NewSize.Width < 760; if (n != _narrow) { _narrow = n; Layout(); } };
        Content = _root;
        Layout();
        Refresh();
    }

    static DataTemplate RowTemplate() => (DataTemplate)XamlReader.Load("""
        <DataTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
          <Grid Padding="0,6" ColumnSpacing="12" Background="Transparent">
            <Grid.ColumnDefinitions>
              <ColumnDefinition Width="Auto"/><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/>
            </Grid.ColumnDefinitions>
            <Border Width="36" Height="36" CornerRadius="18" Background="{Binding AvatarBrush}">
              <TextBlock Text="{Binding Initials}" Foreground="White" FontSize="13" FontWeight="SemiBold" HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Border>
            <StackPanel Grid.Column="1" VerticalAlignment="Center" Spacing="1">
              <TextBlock Text="{Binding Name}" Style="{StaticResource BodyStrongTextBlockStyle}" TextWrapping="NoWrap" TextTrimming="CharacterEllipsis"/>
              <TextBlock Text="{Binding Details}" Style="{StaticResource CaptionTextBlockStyle}" Foreground="{ThemeResource TextFillColorSecondaryBrush}" TextWrapping="NoWrap" TextTrimming="CharacterEllipsis"/>
            </StackPanel>
            <FontIcon Grid.Column="2" Glyph="&#xE80F;" FontSize="13" Foreground="{ThemeResource AccentTextFillColorPrimaryBrush}" Visibility="{Binding HomeVisibility}" VerticalAlignment="Center"/>
          </Grid>
        </DataTemplate>
        """);

    void Layout()
    {
        if (_narrow)
        {
            _root.ColumnDefinitions[0].Width = _showDetailNarrow ? new GridLength(0) : new GridLength(1, GridUnitType.Star);
            _root.ColumnDefinitions[1].Width = _showDetailNarrow ? new GridLength(1, GridUnitType.Star) : new GridLength(0);
            _listPane.Visibility = _showDetailNarrow ? Visibility.Collapsed : Visibility.Visible;
            _detailPane.Visibility = _showDetailNarrow ? Visibility.Visible : Visibility.Collapsed;
        }
        else
        {
            _root.ColumnDefinitions[0].Width = new GridLength(340);
            _root.ColumnDefinitions[1].Width = new GridLength(1, GridUnitType.Star);
            _listPane.Visibility = Visibility.Visible;
            _detailPane.Visibility = Visibility.Visible;
        }
        _back.Visibility = _narrow ? Visibility.Visible : Visibility.Collapsed;
    }

    public void Refresh()
    {
        _rows = Doc.List("people").Items().Select(s => new PersonRow(s)).ToList();
        Fill();
        ShowDetail();
    }

    void Fill()
    {
        var q = _filter.Text.Trim();
        var shown = q.Length == 0 ? _rows : _rows.Where(r => r.Name.Contains(q, StringComparison.CurrentCultureIgnoreCase) || r.Details.Contains(q, StringComparison.CurrentCultureIgnoreCase)).ToList();
        _updating = true;
        _list.ItemsSource = shown;
        _list.SelectedItem = shown.FirstOrDefault(r => r.Handle == Doc.Selected);
        if (_list.SelectedItem != null) _list.ScrollIntoView(_list.SelectedItem);
        _updating = false;
        _count.Text = q.Length == 0 ? Tf("{} Personen", _rows.Count) : Tf("{} von {}", shown.Count, _rows.Count);
    }

    static string Tf(string de, params object[] a) => I18n.Tf(de, a);

    // ---------- person page ----------

    void ShowDetail()
    {
        var h = Doc.Selected;
        var d = h == null ? null : Doc.Person(h);
        BuildBar(d);
        if (d == null)
        {
            _detail.Content = Empty(Glyph.Person, T("Keine Person gewählt"), T("Wähle links eine Person oder lege mit Strg+Umschalt+N eine neue an."));
            return;
        }
        var s = d["summary"]!;
        var page = Col(4);
        page.Padding = new Thickness(24, 8, 24, 32);
        page.MaxWidth = 900;
        page.HorizontalAlignment = HorizontalAlignment.Left;

        // header
        var name = Text(s.S("name"), "TitleTextBlockStyle");
        AutomationProperties.SetHeadingLevel(name, AutomationHeadingLevel.Level1);
        var facts = new List<string>();
        if (s.S("lifespan").Length > 0) facts.Add(s.S("lifespan"));
        facts.Add(Doc.Label(Doc.Types.A("genders"), s.S("gender")));
        facts.Add(s.S("id"));
        var pills = Row(6);
        if (s.B("home")) pills.Children.Add(Pill(T("Hauptperson"), accent: true));
        if (s.B("living")) pills.Children.Add(Pill(T("Lebt vermutlich")));
        if (s.B("private")) pills.Children.Add(Pill(T("Privat")));
        foreach (var t in d.A("tags").Items()) pills.Children.Add(Pill(t.S("name")));
        var header = Row(16, Avatar(s.S("name"), s.S("gender"), 72), Col(4, name, Text(string.Join(" · ", facts), secondary: true), pills));
        page.Children.Add(header);

        // events
        page.Children.Add(Heading(T("Ereignisse")));
        var events = d.A("events").Items().ToList();
        if (events.Count == 0) page.Children.Add(Caption(T("Noch keine Ereignisse.")));
        foreach (var e in events) page.Children.Add(EventRow(e, h!, false));
        page.Children.Add(LinkButton(T("Ereignis hinzufügen"), Glyph.Add, () => _ = AddEvent()));

        // parents and siblings
        page.Children.Add(Heading(T("Eltern")));
        var parents = new List<UIElement>();
        if (d["father"] is JsonObject f) parents.Add(PersonCard(f, T("Vater")));
        if (d["mother"] is JsonObject m) parents.Add(PersonCard(m, T("Mutter")));
        if (parents.Count == 0) page.Children.Add(Caption(T("Keine Eltern eingetragen.")));
        else page.Children.Add(Wrap(parents));
        var addParents = Row(8);
        if (d["father"] is not JsonObject) addParents.Children.Add(LinkButton(T("Vater hinzufügen"), Glyph.Add, () => AddRelative("father")));
        if (d["mother"] is not JsonObject) addParents.Children.Add(LinkButton(T("Mutter hinzufügen"), Glyph.Add, () => AddRelative("mother")));
        if (addParents.Children.Count > 0) page.Children.Add(addParents);

        var siblings = d.A("siblings").Items().ToList();
        if (siblings.Count > 0)
        {
            page.Children.Add(Heading(T("Geschwister")));
            page.Children.Add(Wrap(siblings.Select(x => (UIElement)PersonCard(x, null)).ToList()));
        }

        // partners and children
        page.Children.Add(Heading(T("Partner und Kinder")));
        var families = d.A("families").Items().ToList();
        if (families.Count == 0) page.Children.Add(Caption(T("Keine Partnerschaften eingetragen.")));
        foreach (var fam in families) page.Children.Add(FamilyCard(fam));
        page.Children.Add(Row(8,
            LinkButton(T("Partner hinzufügen"), Glyph.Add, () => AddRelative("partner")),
            LinkButton(T("Geschwister hinzufügen"), Glyph.Add, () => AddRelative("sibling"))));

        // notes
        var notes = d.A("notes").Items().ToList();
        if (notes.Count > 0)
        {
            page.Children.Add(Heading(T("Notizen")));
            foreach (var n in notes) page.Children.Add(Card(Col(4, Caption(n.S("label")), Text(n.S("text"))), 12));
        }
        page.Children.Add(LinkButton(T("Notiz hinzufügen"), Glyph.Note, () => _ = AddNote(h!)));

        var assoc = d.A("associations").Items().ToList();
        if (assoc.Count > 0)
        {
            page.Children.Add(Heading(T("Beziehungen")));
            page.Children.Add(Wrap(assoc.Where(a => a["person"] is JsonObject).Select(a => (UIElement)PersonCard(a["person"]!, a.S("rel"))).ToList()));
        }

        _detail.Content = page;
    }

    void BuildBar(JsonObject? d)
    {
        _bar.PrimaryCommands.Clear();
        _bar.SecondaryCommands.Clear();
        if (d == null) { _bar.Visibility = Visibility.Collapsed; return; }
        _bar.Visibility = Visibility.Visible;
        var h = d["summary"].S("handle");
        _bar.PrimaryCommands.Add(BarButton(T("Bearbeiten"), Glyph.Edit, () => _ = Edit(), "F2"));
        var rel = new AppBarButton { Label = T("Verwandte hinzufügen"), Icon = Icon(Glyph.Add) };
        var fly = new MenuFlyout();
        foreach (var (kind, label) in new[] { ("father", "Vater"), ("mother", "Mutter"), ("partner", "Partner"), ("child", "Kind"), ("sibling", "Geschwister") })
            fly.Items.Add(Item(T(label), () => AddRelative(kind)));
        rel.Flyout = fly;
        _bar.PrimaryCommands.Add(rel);
        _bar.PrimaryCommands.Add(BarButton(T("Ereignis"), Glyph.Calendar, () => _ = AddEvent()));
        _bar.PrimaryCommands.Add(BarButton(T("Ahnentafel"), Glyph.Pedigree, () => _w.SelectNav("pedigree")));
        var home = new AppBarButton { Label = T("Als Hauptperson festlegen"), Icon = Icon(Glyph.Home), IsEnabled = !d["summary"].B("home") };
        home.Click += (_, _) => { Doc.Do("set_home", new { handle = h }); _w.Say(T("Hauptperson festgelegt")); };
        _bar.SecondaryCommands.Add(home);
        _bar.SecondaryCommands.Add(new AppBarSeparator());
        var del = new AppBarButton { Label = T("Person löschen"), Icon = Icon(Glyph.Delete) };
        del.KeyboardAcceleratorTextOverride = I18n.English ? "Del" : "Entf";
        del.Click += (_, _) => Delete();
        _bar.SecondaryCommands.Add(del);
    }

    UIElement EventRow(JsonNode e, string owner, bool family)
    {
        var g = new Grid { ColumnSpacing = 12, Padding = new Thickness(12, 8, 8, 8) };
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var icon = EventIcon(e.S("symbol"), 18);
        icon.VerticalAlignment = VerticalAlignment.Center;
        var what = e.S("label");
        if (e.S("description").Length > 0) what += " – " + e.S("description");
        var where = string.Join(" · ", new[] { e["date"].S("display"), e.S("place_title") }.Where(x => x.Length > 0));
        var texts = Col(1, Text(what, "BodyStrongTextBlockStyle"), Caption(where.Length > 0 ? where : T("ohne Datum und Ort")));
        Grid.SetColumn(texts, 1);
        var edit = IconButton(Glyph.Edit, Tf("{} bearbeiten", e.S("label")), () => _ = EditEvent(e, family));
        var remove = IconButton(Glyph.Delete, Tf("{} entfernen", e.S("label")), () => _ = RemoveEvent(owner, e, family));
        var actions = Row(0, edit, remove);
        Grid.SetColumn(actions, 2);
        g.Children.Add(icon);
        g.Children.Add(texts);
        g.Children.Add(actions);
        var b = new Border { Child = g, CornerRadius = new CornerRadius(6), Background = Res("CardBackgroundFillColorDefaultBrush"), BorderBrush = Res("CardStrokeColorDefaultBrush"), BorderThickness = new Thickness(1), Margin = new Thickness(0, 0, 0, 4) };
        AutomationProperties.SetName(b, $"{what}, {where}");
        return b;
    }

    /// Clickable card for a related person.
    Button PersonCard(JsonNode p, string? role)
    {
        var lines = Col(1, Text(p.S("name"), "BodyStrongTextBlockStyle", wrap: false));
        var sub = string.Join(" · ", new[] { role ?? "", p.S("lifespan") }.Where(x => x.Length > 0));
        if (sub.Length > 0) lines.Children.Add(Caption(sub));
        var b = new Button
        {
            Content = Row(10, Avatar(p.S("name"), p.S("gender"), 32), lines),
            HorizontalContentAlignment = HorizontalAlignment.Left,
            Padding = new Thickness(10, 8, 14, 8),
            MinWidth = 220,
        };
        AutomationProperties.SetName(b, string.Join(", ", new[] { p.S("name"), role ?? "", p.S("lifespan") }.Where(x => x.Length > 0)));
        ToolTipService.SetToolTip(b, T("Personenseite öffnen"));
        var handle = p.S("handle");
        b.Click += (_, _) => _w.OpenPerson(handle);
        return b;
    }

    static UIElement Wrap(List<UIElement> items)
    {
        var g = new VariableSizedWrapGrid { Orientation = Orientation.Horizontal, ItemWidth = 280, ItemHeight = 60 };
        foreach (var i in items) { if (i is FrameworkElement fe) { fe.Margin = new Thickness(0, 0, 8, 8); fe.HorizontalAlignment = HorizontalAlignment.Stretch; fe.VerticalAlignment = VerticalAlignment.Stretch; } g.Children.Add(i); }
        return g;
    }

    static HyperlinkButton LinkButton(string text, string glyph, Action click)
    {
        var b = new HyperlinkButton { Content = Row(6, Icon(glyph, 12), new TextBlock { Text = text }), Padding = new Thickness(4) };
        AutomationProperties.SetName(b, text);
        b.Click += (_, _) => click();
        return b;
    }

    UIElement FamilyCard(JsonNode fam)
    {
        var c = Col(8);
        var famHandle = fam.S("handle");
        var title = fam["spouse"] is JsonObject sp ? (UIElement)PersonCard(sp, fam.S("rel_label")) : Caption(Tf("{} (ohne Partner)", fam.S("rel_label")));
        c.Children.Add(title);
        foreach (var e in fam.A("events").Items()) c.Children.Add(EventRow(e, famHandle, true));
        var kids = fam.A("children").Items().ToList();
        if (kids.Count > 0)
        {
            c.Children.Add(Text(Tf("Kinder ({})", kids.Count), "BodyStrongTextBlockStyle"));
            c.Children.Add(Wrap(kids.Select(k => (UIElement)PersonCard(k, null)).ToList()));
        }
        c.Children.Add(Row(8,
            LinkButton(T("Kind hinzufügen"), Glyph.Add, () => AddChild(famHandle)),
            LinkButton(T("Familienereignis hinzufügen"), Glyph.Calendar, () => _ = Editors.AddEventAsync(XamlRoot, famHandle, familyEvent: true))));
        var card = Card(c, 12);
        card.Margin = new Thickness(0, 0, 0, 8);
        return card;
    }

    // ---------- actions ----------

    public bool Edit()
    {
        if (Doc.Selected == null) return false;
        _ = Editors.EditPersonAsync(XamlRoot ?? _w.XamlRootOf, Doc.Selected);
        return true;
    }

    public bool AddNew() => false;

    public bool Delete()
    {
        if (Doc.Selected == null) return false;
        _ = DeleteAsync(Doc.Selected);
        return true;
    }

    async Task DeleteAsync(string handle)
    {
        var name = Doc.Person(handle)?["summary"].S("name") ?? "";
        var r = await Ask(XamlRoot, T("Person löschen?"), Tf("„{}“ und ihre Ereignisse werden aus dem Stammbaum entfernt. Mit Strg+Z lässt sich das rückgängig machen.", name), T("Löschen"));
        if (r != ContentDialogResult.Primary) return;
        Doc.Do("delete", new { kind = "people", handle });
        Doc.Select(Doc.Info.S("home") is { Length: > 0 } home ? home : null);
        Refresh();
    }

    void AddRelative(string kind)
    {
        if (Doc.Selected == null) return;
        var data = Doc.Do("person_add", new { relative_of = Doc.Selected, kind });
        if (data?["summary"] is { } s) Created(s.S("handle"));
    }

    void AddChild(string family)
    {
        var data = Doc.Do("person_add", new { family });
        if (data?["summary"] is { } s) Created(s.S("handle"));
    }

    /// A new person exists: show it and open the editor so the name can be typed right away.
    void Created(string handle)
    {
        Doc.Select(handle);
        Refresh();
        _ = Editors.EditPersonAsync(XamlRoot, handle);
    }

    async Task AddEvent()
    {
        if (Doc.Selected != null) await Editors.AddEventAsync(XamlRoot, Doc.Selected);
    }

    async Task EditEvent(JsonNode e, bool family) => await Editors.EditEventAsync(XamlRoot, e, family);

    async Task RemoveEvent(string owner, JsonNode e, bool family)
    {
        var r = await Ask(XamlRoot, T("Ereignis entfernen?"), Tf("„{}“ wird entfernt.", e.S("label")), T("Entfernen"));
        if (r != ContentDialogResult.Primary) return;
        if (family) Doc.Do("delete", new { kind = "events", handle = e.S("handle") });
        else Doc.Do("event_remove", new { person = owner, @event = e.S("handle") });
    }

    async Task AddNote(string person)
    {
        var text = await Prompt(XamlRoot, T("Notiz hinzufügen"), T("Text"), T("Hinzufügen"), multiline: true);
        if (!string.IsNullOrWhiteSpace(text)) Doc.Do("add", new { kind = "notes", text, attach_to = person });
    }
}
