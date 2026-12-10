// Small helpers to build WinUI controls in code, using Windows 11 theme resources.
using System.Text.Json.Nodes;
using Microsoft.UI;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.System;
using Windows.UI;

namespace Kintree;

public static class Glyph
{
    public const string Add = "", Edit = "", Delete = "", Save = "", Open = "",
        People = "", Person = "", Search = "", Undo = "", Redo = "", Home = "",
        Settings = "", Tools = "", Place = "", Source = "", Note = "", Calendar = "",
        Repository = "", Tag = "", Media = "", Pedigree = "", Descendants = "",
        Link = "", Help = "", FullScreen = "", Export = "", Check = "", Family = "",
        New = "", Info = "", Up = "", Down = "", Back = "", Forward = "",
        Lock = "", Star = "";
}

public static class Ui
{
    /// The theme chosen in Kintree (Default = like Windows). Code-built elements look their brushes up for
    /// this theme, so "Hell" also works while Windows is dark (and the other way round).
    public static ElementTheme Theme { get; set; } = ElementTheme.Default;

    public static Brush Res(string key)
    {
        var app = Application.Current.Resources;
        if (Theme != ElementTheme.Default)
        {
            var names = Theme == ElementTheme.Light ? new[] { "Light" } : new[] { "Dark", "Default" };
            // Brushes in the theme dictionaries resolve their colour against the app theme, so build
            // them from the colour of the chosen theme (same key without "Brush").
            if (key.EndsWith("Brush") && Find(app, names, key[..^5]) is Color c)
            {
                if (!Made.TryGetValue((Theme, key), out var made)) Made[(Theme, key)] = made = new SolidColorBrush(c);
                return made;
            }
            if (Find(app, names, key) is Brush b) return b;
        }
        return (Brush)app[key];
    }

    static readonly Dictionary<(ElementTheme, string), Brush> Made = new();

    /// Looks a key up in the theme dictionaries of `dict` and of all dictionaries merged into it (at any depth).
    static object? Find(ResourceDictionary dict, string[] themes, string key, bool inTheme = false)
    {
        if (inTheme && dict.TryGetValue(key, out var direct)) return direct;
        foreach (var n in themes)
            if (dict.ThemeDictionaries.TryGetValue(n, out var td) && td is ResourceDictionary rd && Find(rd, themes, key, true) is { } v)
                return v;
        foreach (var m in dict.MergedDictionaries)
            if (Find(m, themes, key, inTheme) is { } hit) return hit;
        return null;
    }

    public static Style Sty(string key) => (Style)Application.Current.Resources[key];
    public static string T(string de) => I18n.T(de);

    public static TextBlock Text(string text, string style = "BodyTextBlockStyle", bool secondary = false, bool wrap = true)
    {
        var t = new TextBlock { Text = text, Style = Sty(style), TextWrapping = wrap ? TextWrapping.Wrap : TextWrapping.NoWrap, TextTrimming = wrap ? TextTrimming.None : TextTrimming.CharacterEllipsis };
        if (secondary) t.Foreground = Res("TextFillColorSecondaryBrush");
        return t;
    }

    public static TextBlock Title(string text) => Text(text, "TitleTextBlockStyle");
    public static TextBlock Subtitle(string text) => Text(text, "SubtitleTextBlockStyle");
    public static TextBlock Caption(string text) => Text(text, "CaptionTextBlockStyle", secondary: true);

    /// Section heading, marked as a heading for screen readers.
    public static TextBlock Heading(string text, AutomationHeadingLevel level = AutomationHeadingLevel.Level2)
    {
        var t = Text(text, "BodyStrongTextBlockStyle");
        t.Margin = new Thickness(0, 12, 0, 4);
        AutomationProperties.SetHeadingLevel(t, level);
        return t;
    }

    public static FontIcon Icon(string glyph, double size = 16) => new() { Glyph = glyph, FontSize = size };

    public static Button Button(string label, Action onClick, string? glyph = null, bool accent = false, string? tip = null)
    {
        var b = new Button();
        if (accent) b.Style = Sty("AccentButtonStyle");
        b.Content = glyph == null ? label : Row(8, Icon(glyph, 14), new TextBlock { Text = label, VerticalAlignment = VerticalAlignment.Center });
        AutomationProperties.SetName(b, label);
        b.Click += (_, _) => onClick();
        if (tip != null) ToolTipService.SetToolTip(b, tip);
        return b;
    }

    public static Button IconButton(string glyph, string tip, Action onClick)
    {
        var b = new Button { Content = Icon(glyph, 14), Padding = new Thickness(8), Background = new SolidColorBrush(Colors.Transparent), BorderThickness = new Thickness(0) };
        ToolTipService.SetToolTip(b, tip);
        AutomationProperties.SetName(b, tip);
        b.Click += (_, _) => onClick();
        return b;
    }

    public static AppBarButton BarButton(string label, string glyph, Action onClick, string? shortcut = null)
    {
        var b = new AppBarButton { Label = label, Icon = Icon(glyph) };
        if (shortcut != null) ToolTipService.SetToolTip(b, $"{label} ({shortcut})");
        b.Click += (_, _) => onClick();
        return b;
    }

    public static StackPanel Row(double spacing, params UIElement[] children)
    {
        var p = new StackPanel { Orientation = Orientation.Horizontal, Spacing = spacing };
        foreach (var c in children) p.Children.Add(c);
        return p;
    }

    public static StackPanel Col(double spacing, params UIElement[] children)
    {
        var p = new StackPanel { Spacing = spacing };
        foreach (var c in children) p.Children.Add(c);
        return p;
    }

    /// Rounded card like the Windows 11 settings pages.
    public static Border Card(UIElement content, double padding = 16) => new()
    {
        Background = Res("CardBackgroundFillColorDefaultBrush"),
        BorderBrush = Res("CardStrokeColorDefaultBrush"),
        BorderThickness = new Thickness(1),
        CornerRadius = new CornerRadius(8),
        Padding = new Thickness(padding),
        Child = content,
    };

    /// Settings-style row: icon, title + description on the left, a control on the right.
    public static Border SettingRow(string glyph, string title, string description, FrameworkElement control)
    {
        var g = new Grid { ColumnSpacing = 16 };
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var icon = Icon(glyph, 20);
        icon.VerticalAlignment = VerticalAlignment.Center;
        var texts = Col(2, Text(title), Caption(description));
        texts.VerticalAlignment = VerticalAlignment.Center;
        control.VerticalAlignment = VerticalAlignment.Center;
        AutomationProperties.SetName(control, title);
        Grid.SetColumn(texts, 1);
        Grid.SetColumn(control, 2);
        g.Children.Add(icon);
        g.Children.Add(texts);
        g.Children.Add(control);
        return Card(g);
    }

    public static Border Pill(string text, bool accent = false)
    {
        var t = new TextBlock { Text = text, Style = Sty("CaptionTextBlockStyle") };
        if (accent) t.Foreground = Res("TextOnAccentFillColorPrimaryBrush");
        return new Border
        {
            Background = accent ? Res("AccentFillColorDefaultBrush") : Res("ControlFillColorSecondaryBrush"),
            CornerRadius = new CornerRadius(10),
            Padding = new Thickness(10, 3, 10, 3),
            Child = t,
        };
    }

    public static MenuFlyoutItem Item(string text, Action onClick, string? glyph = null, VirtualKey? key = null, VirtualKeyModifiers mod = VirtualKeyModifiers.None)
    {
        var i = new MenuFlyoutItem { Text = text };
        if (glyph != null) i.Icon = Icon(glyph);
        if (key != null) i.KeyboardAccelerators.Add(new Microsoft.UI.Xaml.Input.KeyboardAccelerator { Key = key.Value, Modifiers = mod });
        i.Click += (_, _) => onClick();
        return i;
    }

    public static async Task<ContentDialogResult> Ask(XamlRoot root, string title, string message, string primary, string? secondary = null, string? close = null)
    {
        var d = new ContentDialog
        {
            XamlRoot = root,
            Title = title,
            Content = new TextBlock { Text = message, TextWrapping = TextWrapping.Wrap },
            PrimaryButtonText = primary,
            SecondaryButtonText = secondary ?? "",
            CloseButtonText = close ?? T("Abbrechen"),
            DefaultButton = ContentDialogButton.Primary,
        };
        return await d.ShowAsync();
    }

    /// A dialog with any content; true when the primary button was chosen.
    public static async Task<bool> Dialog(XamlRoot root, string title, UIElement content, string primary, Control? focus = null)
    {
        var d = new ContentDialog
        {
            XamlRoot = root,
            Title = title,
            Content = new ScrollViewer { Content = content, VerticalScrollBarVisibility = ScrollBarVisibility.Auto },
            PrimaryButtonText = primary,
            CloseButtonText = T("Abbrechen"),
            DefaultButton = ContentDialogButton.Primary,
        };
        if (focus != null) d.Opened += (_, _) => focus.Focus(FocusState.Programmatic);
        return await d.ShowAsync() == ContentDialogResult.Primary;
    }

    public static async Task<string?> Prompt(XamlRoot root, string title, string header, string primary, string initial = "", bool multiline = false)
    {
        var box = new TextBox { Header = header, Text = initial, AcceptsReturn = multiline, TextWrapping = multiline ? TextWrapping.Wrap : TextWrapping.NoWrap, MinHeight = multiline ? 160 : 0, MinWidth = 360 };
        return await Dialog(root, title, box, primary, box) ? box.Text : null;
    }

    public static TextBox Field(string header, string value, bool multiline = false)
        => new() { Header = header, Text = value, AcceptsReturn = multiline, TextWrapping = multiline ? TextWrapping.Wrap : TextWrapping.NoWrap, MinHeight = multiline ? 120 : 0 };

    /// ComboBox over core type lists ({value, label}); free values from files are kept as an extra entry.
    public static ComboBox Choice(string header, JsonArray options, string current)
    {
        var c = new ComboBox { Header = header, HorizontalAlignment = HorizontalAlignment.Stretch, DisplayMemberPath = "Label", SelectedValuePath = "Value" };
        var items = options.Items().Select(o => new Option(o.S("value") is { Length: > 0 } v ? v : o["value"]?.ToString() ?? "", o.S("label"))).ToList();
        if (current.Length > 0 && items.All(i => i.Value != current)) items.Add(new Option(current, current));
        c.ItemsSource = items;
        c.SelectedValue = current;
        return c;
    }

    public sealed record Option(string Value, string Label)
    {
        public override string ToString() => Label;
    }

    /// Placeholder for empty pages.
    public static UIElement Empty(string glyph, string title, string text, params UIElement[] actions)
    {
        var p = new StackPanel { HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, Spacing = 8, MaxWidth = 440 };
        p.Children.Add(new FontIcon { Glyph = glyph, FontSize = 40, Foreground = Res("TextFillColorTertiaryBrush"), HorizontalAlignment = HorizontalAlignment.Center });
        var h = new TextBlock { Text = title, Style = Sty("SubtitleTextBlockStyle"), HorizontalAlignment = HorizontalAlignment.Center, TextAlignment = TextAlignment.Center, TextWrapping = TextWrapping.Wrap };
        AutomationProperties.SetHeadingLevel(h, AutomationHeadingLevel.Level1);
        p.Children.Add(h);
        p.Children.Add(new TextBlock { Text = text, Style = Sty("BodyTextBlockStyle"), Foreground = Res("TextFillColorSecondaryBrush"), TextAlignment = TextAlignment.Center, TextWrapping = TextWrapping.Wrap });
        if (actions.Length > 0)
        {
            var r = Row(8, actions);
            r.HorizontalAlignment = HorizontalAlignment.Center;
            r.Margin = new Thickness(0, 8, 0, 0);
            p.Children.Add(r);
        }
        return p;
    }

    /// Round avatar with initials; the colour hints at the gender like in the egui app.
    public static Border Avatar(string name, string gender, double size)
    {
        var c = gender switch { "M" => ParseColor("#4A7FB0"), "F" => ParseColor("#B0577A"), _ => ParseColor("#7A7F87") };
        var parts = name.Split(' ', StringSplitOptions.RemoveEmptyEntries);
        var initials = parts.Length == 0 ? "?" : parts.Length == 1 ? parts[0][..1] : parts[0][..1] + parts[^1][..1];
        var b = new Border
        {
            Width = size,
            Height = size,
            CornerRadius = new CornerRadius(size / 2),
            Background = new SolidColorBrush(c),
            Child = new TextBlock { Text = initials.ToUpperInvariant(), FontSize = size * 0.38, Foreground = new SolidColorBrush(Colors.White), HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, FontWeight = FontWeights.SemiBold },
        };
        AutomationProperties.SetAccessibilityView(b, Microsoft.UI.Xaml.Automation.Peers.AccessibilityView.Raw);
        return b;
    }

    /// Icon for an event type from the core's neutral symbol name.
    public static FontIcon EventIcon(string symbol, double size = 16)
    {
        string? glyph = symbol switch
        {
            "star" => Glyph.Star, "heart" => "", "heart-break" => "", "briefcase" => "",
            "house" => Glyph.Home, "graduation" => "", "airplane" => "", "shield" => "",
            "list" => "", "calendar" => Glyph.Calendar, _ => null,
        };
        if (glyph != null) return Icon(glyph, size);
        // symbols the Fluent icon font has no fitting glyph for
        var text = symbol switch { "cross" => "✝", "drop" => "\U0001F4A7", "flower" => "⚘", _ => "•" };
        return new FontIcon { Glyph = text, FontSize = size, FontFamily = new FontFamily("Segoe UI Symbol") };
    }

    public static Color ParseColor(string hex)
    {
        hex = hex.TrimStart('#');
        if (hex.Length < 6) return Colors.Gray;
        return Color.FromArgb(255, Convert.ToByte(hex[..2], 16), Convert.ToByte(hex[2..4], 16), Convert.ToByte(hex[4..6], 16));
    }

    /// Whether keyboard focus is in a text field (then Del, Ctrl+Z … belong to the field).
    public static bool TypingIn(XamlRoot? root)
    {
        if (root == null) return false;
        var f = Microsoft.UI.Xaml.Input.FocusManager.GetFocusedElement(root);
        return f is TextBox or PasswordBox or AutoSuggestBox or RichEditBox;
    }
}
