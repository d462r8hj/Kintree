// Ahnentafel (pedigree chart, drawn on a zoomable canvas) and descendants (TreeView).
// Every person box is a real button: reachable with Tab, read by screen readers.
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using static Kintree.Ui;

namespace Kintree;

public sealed class PedigreePage : UserControl, IPage
{
    readonly MainWindow _w;
    readonly Canvas _canvas = new();
    readonly ScrollViewer _scroll = new()
    {
        ZoomMode = ZoomMode.Enabled, MinZoomFactor = 0.3f, MaxZoomFactor = 2.5f,
        HorizontalScrollBarVisibility = ScrollBarVisibility.Auto, VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
        HorizontalScrollMode = ScrollMode.Enabled, VerticalScrollMode = ScrollMode.Enabled,
    };
    readonly TextBlock _title = Text("", "SubtitleTextBlockStyle", wrap: false);
    readonly ComboBox _gens = new() { MinWidth = 150 };
    string? _root;

    const double BoxW = 220, BoxH = 58, GapX = 56, GapY = 12;

    public PedigreePage(MainWindow w)
    {
        _w = w;
        for (int g = 3; g <= 6; g++) _gens.Items.Add(new Ui.Option(g.ToString(), I18n.Tf("{} Generationen", g)));
        _gens.SelectedIndex = Math.Clamp(_w.Prefs.Generations, 3, 6) - 3;
        AutomationProperties.SetName(_gens, T("Generationen"));
        _gens.SelectionChanged += (_, _) =>
        {
            _w.Prefs.Generations = _gens.SelectedIndex + 3;
            _w.Prefs.Save();
            Draw();
            FitSoon();
        };

        var bar = new CommandBar { DefaultLabelPosition = CommandBarDefaultLabelPosition.Right };
        bar.PrimaryCommands.Add(BarButton(T("Hauptperson"), Glyph.Home, () => { _root = Doc.Info.S("home"); Draw(); }));
        bar.PrimaryCommands.Add(BarButton(T("Personenseite öffnen"), Glyph.Person, () => { if (_root != null) _w.OpenPerson(_root); }));
        bar.PrimaryCommands.Add(BarButton(T("Vergrößern"), "", () => Zoom(1.25f), "Ctrl+Plus"));
        bar.PrimaryCommands.Add(BarButton(T("Verkleinern"), "", () => Zoom(0.8f), "Ctrl+Minus"));
        bar.PrimaryCommands.Add(BarButton(T("Einpassen"), "", Fit));

        // title on its own line, generations and commands below it
        AutomationProperties.SetHeadingLevel(_title, AutomationHeadingLevel.Level1);
        _gens.VerticalAlignment = VerticalAlignment.Center;
        var tools = new Grid { ColumnSpacing = 12 };
        tools.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        tools.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        bar.HorizontalAlignment = HorizontalAlignment.Left;
        Grid.SetColumn(bar, 1);
        tools.Children.Add(_gens);
        tools.Children.Add(bar);
        var top = Col(4, _title, tools);
        top.Padding = new Thickness(24, 12, 16, 4);
        _scroll.Content = new Border { Child = _canvas, Padding = new Thickness(24) };
        var root = new Grid();
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        root.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        Grid.SetRow(_scroll, 1);
        root.Children.Add(top);
        root.Children.Add(_scroll);
        root.KeyboardAccelerators.Add(Accel(Windows.System.VirtualKey.Add, () => Zoom(1.25f)));
        root.KeyboardAccelerators.Add(Accel((Windows.System.VirtualKey)187, () => Zoom(1.25f)));
        root.KeyboardAccelerators.Add(Accel(Windows.System.VirtualKey.Subtract, () => Zoom(0.8f)));
        root.KeyboardAccelerators.Add(Accel((Windows.System.VirtualKey)189, () => Zoom(0.8f)));
        Content = root;
        _scroll.Loaded += (_, _) => FitSoon();
        Refresh();
    }

    /// Fit once the canvas has its size (after layout).
    void FitSoon()
    {
        void Once(object? s, object e) { _scroll.LayoutUpdated -= Once; Fit(); }
        _scroll.LayoutUpdated += Once;
    }

    static Microsoft.UI.Xaml.Input.KeyboardAccelerator Accel(Windows.System.VirtualKey key, Action a)
    {
        var k = new Microsoft.UI.Xaml.Input.KeyboardAccelerator { Key = key, Modifiers = Windows.System.VirtualKeyModifiers.Control };
        k.Invoked += (_, e) => { e.Handled = true; a(); };
        return k;
    }

    void Zoom(float factor) => _scroll.ChangeView(null, null, Math.Clamp(_scroll.ZoomFactor * factor, _scroll.MinZoomFactor, _scroll.MaxZoomFactor));

    void Fit()
    {
        if (_canvas.Width <= 0 || _scroll.ViewportWidth <= 0) return;
        var z = (float)Math.Min((_scroll.ViewportWidth - 8) / (_canvas.Width + 48), (_scroll.ViewportHeight - 8) / (_canvas.Height + 48));
        _scroll.ChangeView(0, 0, Math.Clamp(z, _scroll.MinZoomFactor, 1f));
    }

    public void Refresh()
    {
        _root = Doc.Selected ?? Doc.Info.S("home");
        Draw();
    }

    void Draw()
    {
        _canvas.Children.Clear();
        if (string.IsNullOrEmpty(_root))
        {
            _title.Text = T("Ahnentafel");
            return;
        }
        var gens = _gens.SelectedIndex + 3;
        JsonObject data;
        try { data = Core.Obj("pedigree", new { handle = _root, generations = gens }); }
        catch { return; }
        var nodes = data.A("nodes").Items().ToDictionary(n => n.L("n"));
        var rootName = nodes.TryGetValue(1, out var r) ? r.S("name") : "";
        _title.Text = I18n.Tf("Vorfahren von {}", rootName);

        var maxGen = nodes.Values.Select(n => (int)n.L("generation")).DefaultIfEmpty(0).Max();
        var slots = 1 << maxGen;                      // boxes in the last generation
        var height = slots * (BoxH + GapY);
        _canvas.Width = (maxGen + 1) * (BoxW + GapX);
        _canvas.Height = height;
        var stroke = Res("ControlStrongStrokeColorDefaultBrush");

        (double X, double Y) Pos(long n, int gen)
        {
            var index = n - (1L << gen);              // position within the generation
            var band = height / (1 << gen);
            return (gen * (BoxW + GapX), index * band + band / 2 - BoxH / 2);
        }

        // lines first, boxes on top
        foreach (var (n, node) in nodes)
        {
            var gen = (int)node.L("generation");
            var (x, y) = Pos(n, gen);
            foreach (var parent in new[] { n * 2, n * 2 + 1 })
            {
                if (!nodes.ContainsKey(parent)) continue;
                var (px, py) = Pos(parent, gen + 1);
                var midX = x + BoxW + GapX / 2;
                var line = new Polyline { Stroke = stroke, StrokeThickness = 1.5 };
                line.Points.Add(new Windows.Foundation.Point(x + BoxW, y + BoxH / 2));
                line.Points.Add(new Windows.Foundation.Point(midX, y + BoxH / 2));
                line.Points.Add(new Windows.Foundation.Point(midX, py + BoxH / 2));
                line.Points.Add(new Windows.Foundation.Point(px, py + BoxH / 2));
                _canvas.Children.Add(line);
            }
        }
        foreach (var (n, node) in nodes.OrderBy(kv => kv.Key))
        {
            var gen = (int)node.L("generation");
            var (x, y) = Pos(n, gen);
            var box = Box(node, n == 1, Role(n));
            Canvas.SetLeft(box, x);
            Canvas.SetTop(box, y);
            _canvas.Children.Add(box);
        }
    }

    /// Relation to the person in the centre, for screen readers ("Vater", "Großmutter väterlicherseits" …).
    static string Role(long n)
    {
        if (n == 1) return "";
        int gen = 63 - System.Numerics.BitOperations.LeadingZeroCount((ulong)n);
        var female = n % 2 == 1;
        return gen switch
        {
            1 => T(female ? "Mutter" : "Vater"),
            2 => T(female ? "Großmutter" : "Großvater"),
            3 => T(female ? "Urgroßmutter" : "Urgroßvater"),
            _ => I18n.Tf("Vorfahr in Generation {}", gen),
        };
    }

    Button Box(JsonNode p, bool root, string role)
    {
        var name = Text(p.S("name"), "BodyStrongTextBlockStyle", wrap: false);
        var sub = Caption(p.S("lifespan"));
        sub.TextWrapping = TextWrapping.NoWrap;
        var accent = p.S("gender") switch { "M" => "#4A7FB0", "F" => "#B0577A", _ => "#7A7F87" };
        var stripe = new Border { Width = 4, CornerRadius = new CornerRadius(2), Background = new SolidColorBrush(ParseColor(accent)) };
        var content = new Grid { ColumnSpacing = 10 };
        content.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        content.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        var texts = Col(1, name, sub);
        texts.VerticalAlignment = VerticalAlignment.Center;
        Grid.SetColumn(texts, 1);
        content.Children.Add(stripe);
        content.Children.Add(texts);
        var b = new Button
        {
            Width = BoxW, Height = BoxH, Padding = new Thickness(8, 6, 10, 6),
            HorizontalContentAlignment = HorizontalAlignment.Stretch, VerticalContentAlignment = VerticalAlignment.Stretch,
            Content = content,
        };
        if (root) b.Style = Sty("AccentButtonStyle");
        AutomationProperties.SetName(b, string.Join(", ", new[] { role, p.S("name"), p.S("lifespan") }.Where(x => x.Length > 0)));
        ToolTipService.SetToolTip(b, root ? T("Doppelklick: Personenseite öffnen") : T("Klick: in die Mitte holen · Doppelklick: Personenseite"));
        var handle = p.S("handle");
        b.Click += (_, _) => { if (handle != _root) { _root = handle; Doc.Select(handle); Draw(); } };
        b.DoubleTapped += (_, _) => _w.OpenPerson(handle);
        var fly = new MenuFlyout();
        fly.Items.Add(Item(T("In die Mitte holen"), () => { _root = handle; Doc.Select(handle); Draw(); }, Glyph.Pedigree));
        fly.Items.Add(Item(T("Personenseite öffnen"), () => _w.OpenPerson(handle), Glyph.Person));
        b.ContextFlyout = fly;
        return b;
    }
}

public sealed class DescendantsPage : UserControl, IPage
{
    readonly MainWindow _w;
    readonly TreeView _tree = new() { SelectionMode = TreeViewSelectionMode.None, CanDragItems = false, CanReorderItems = false };
    readonly TextBlock _title = Text("", "SubtitleTextBlockStyle", wrap: false);
    readonly Dictionary<TreeViewNode, string> _handles = new();

    public DescendantsPage(MainWindow w)
    {
        _w = w;
        _tree.ItemInvoked += (_, e) =>
        {
            if (e.InvokedItem is TreeViewNode n && _handles.TryGetValue(n, out var h)) _w.OpenPerson(h);
        };
        AutomationProperties.SetName(_tree, T("Nachkommen"));
        AutomationProperties.SetHeadingLevel(_title, AutomationHeadingLevel.Level1);
        var hint = Caption(T("Eintrag wählen, um die Personenseite zu öffnen. Pfeiltasten klappen auf und zu."));
        var head = Col(4, _title, hint);
        head.Padding = new Thickness(24, 16, 24, 8);
        var root = new Grid();
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        root.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        _tree.Margin = new Thickness(12, 0, 12, 12);
        Grid.SetRow(_tree, 1);
        root.Children.Add(head);
        root.Children.Add(_tree);
        Content = root;
        Refresh();
    }

    public void Refresh()
    {
        _tree.RootNodes.Clear();
        _handles.Clear();
        var h = Doc.Selected ?? Doc.Info.S("home");
        if (string.IsNullOrEmpty(h)) return;
        JsonNode? data;
        try { data = Core.Call("descendants", new { handle = h, generations = 8 }); }
        catch { return; }
        if (data == null) return;
        _title.Text = I18n.Tf("Nachkommen von {}", data.S("name"));
        var root = Node(data, 0);
        _tree.RootNodes.Add(root);
    }

    TreeViewNode Node(JsonNode p, int depth)
    {
        var n = new TreeViewNode { Content = Label(p, null), IsExpanded = depth < 2 };
        _handles[n] = p.S("handle");
        foreach (var fam in p.A("families").Items())
        {
            var spouse = fam["spouse"] as JsonObject;
            var kids = fam.A("children").Items().ToList();
            // one level per partnership, so children of different partners stay apart
            var f = new TreeViewNode
            {
                Content = spouse != null ? I18n.Tf("mit {}", Label(spouse, null)) : T("Partner unbekannt"),
                IsExpanded = depth < 2,
            };
            if (spouse != null) _handles[f] = spouse.S("handle");
            foreach (var k in kids) f.Children.Add(Node(k, depth + 1));
            if (kids.Count == 0 && spouse == null) continue;
            n.Children.Add(f);
        }
        return n;
    }

    static string Label(JsonNode p, string? prefix)
    {
        var s = p.S("lifespan").Length > 0 ? $"{p.S("name")}  ({p.S("lifespan")})" : p.S("name");
        return prefix == null ? s : $"{prefix} {s}";
    }
}
