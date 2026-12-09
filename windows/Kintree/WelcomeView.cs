// Shown while no family tree is open: start new, open a file, look at the example, recent files.
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media.Imaging;
using static Kintree.Ui;

namespace Kintree;

public sealed class WelcomeView : UserControl
{
    public WelcomeView(MainWindow w)
    {
        var page = Col(16);
        page.HorizontalAlignment = HorizontalAlignment.Center;
        page.VerticalAlignment = VerticalAlignment.Center;
        page.MaxWidth = 560;
        page.Padding = new Thickness(24);

        var logo = new Image { Source = new BitmapImage(new Uri(Path.Combine(AppContext.BaseDirectory, "Assets", "logo.png"))), Width = 64, Height = 64, HorizontalAlignment = HorizontalAlignment.Left };
        AutomationProperties.SetAccessibilityView(logo, Microsoft.UI.Xaml.Automation.Peers.AccessibilityView.Raw);
        var title = Text(T("Willkommen bei Kintree"), "TitleLargeTextBlockStyle");
        AutomationProperties.SetHeadingLevel(title, AutomationHeadingLevel.Level1);
        page.Children.Add(logo);
        page.Children.Add(title);
        page.Children.Add(Text(T("Freie Ahnenforschung, kompatibel mit Gramps, Gramps Web und GEDCOM. Deine Daten bleiben in deinen Dateien."), secondary: true));

        var actions = Col(8,
            Choice(Glyph.New, T("Neuer Stammbaum"), T("Mit einer ersten Person beginnen"), w.NewTree),
            Choice(Glyph.Open, T("Stammbaum öffnen …"), T(".gramps, .gpkg oder GEDCOM (.ged)"), () => _ = w.OpenDialogAsync()),
            Choice(Glyph.People, T("Beispiel ansehen"), T("Familie Brandt über vier Generationen"), () => _ = w.OpenSampleAsync()));
        page.Children.Add(actions);

        var recent = w.Prefs.Recent.Where(File.Exists).Take(5).ToList();
        if (recent.Count > 0)
        {
            page.Children.Add(Heading(T("Zuletzt geöffnet")));
            foreach (var r in recent)
            {
                var path = r;
                var b = new HyperlinkButton { Content = Col(0, Text(Path.GetFileName(r)), Caption(Path.GetDirectoryName(r) ?? "")) };
                AutomationProperties.SetName(b, Path.GetFileName(r));
                b.Click += (_, _) => w.OpenPath(path);
                page.Children.Add(b);
            }
        }
        page.Children.Add(Caption(T("Tipp: Dateien lassen sich auch einfach ins Fenster ziehen.")));
        Content = new ScrollViewer { Content = page, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
    }

    static Button Choice(string glyph, string title, string text, Action click)
    {
        var g = new Grid { ColumnSpacing = 16 };
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        var icon = Icon(glyph, 22);
        icon.VerticalAlignment = VerticalAlignment.Center;
        var texts = Col(2, Text(title, "BodyStrongTextBlockStyle"), Caption(text));
        Grid.SetColumn(texts, 1);
        g.Children.Add(icon);
        g.Children.Add(texts);
        var b = new Button { Content = g, HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Left, Padding = new Thickness(16, 12, 16, 12) };
        AutomationProperties.SetName(b, title);
        AutomationProperties.SetHelpText(b, text);
        b.Click += (_, _) => click();
        return b;
    }
}
