// Settings in the style of the Windows 11 settings app.
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using static Kintree.Ui;

namespace Kintree;

public sealed class SettingsPage : UserControl, IPage
{
    readonly MainWindow _w;

    public SettingsPage(MainWindow w)
    {
        _w = w;
        Refresh();
    }

    public void Refresh()
    {
        var page = Col(4);
        page.Padding = new Thickness(32, 20, 32, 32);
        page.MaxWidth = 900;
        page.HorizontalAlignment = HorizontalAlignment.Left;
        var title = Text(T("Einstellungen"), "TitleTextBlockStyle");
        AutomationProperties.SetHeadingLevel(title, AutomationHeadingLevel.Level1);
        page.Children.Add(title);

        page.Children.Add(Heading(T("Darstellung")));
        var lang = new ComboBox { MinWidth = 200 };
        var langs = new List<Ui.Option> { new("", T("Wie Windows")), new("de", "Deutsch"), new("en", "English") };
        lang.ItemsSource = langs;
        lang.SelectedItem = langs.FirstOrDefault(l => l.Value == _w.Prefs.Lang) ?? langs[0];
        lang.SelectionChanged += (_, _) => { if (lang.SelectedItem is Ui.Option o && o.Value != _w.Prefs.Lang) _w.SetLanguage(o.Value); };
        page.Children.Add(SettingRow("", T("Sprache"), T("Sprache der Oberfläche und der Berichte"), lang));

        var theme = new ComboBox { MinWidth = 200 };
        var themes = new List<Ui.Option> { new("", T("Wie Windows")), new("Light", T("Hell")), new("Dark", T("Dunkel")) };
        theme.ItemsSource = themes;
        theme.SelectedItem = themes.FirstOrDefault(t => t.Value == _w.Prefs.Theme) ?? themes[0];
        theme.SelectionChanged += (_, _) => { if (theme.SelectedItem is Ui.Option o) _w.SetTheme(o.Value); };
        page.Children.Add(SettingRow("", T("Farbschema"), T("Hell, dunkel oder wie in Windows eingestellt"), theme));

        if (Doc.IsOpen)
        {
            page.Children.Add(Heading(T("Stammbaum")));
            var header = (JsonObject)(Doc.Info["header"]?.DeepClone() ?? new JsonObject());
            var name = new TextBox { Text = header.S("researcher"), MinWidth = 260 };
            var email = new TextBox { Text = header.S("email"), MinWidth = 260, InputScope = new Microsoft.UI.Xaml.Input.InputScope { Names = { new Microsoft.UI.Xaml.Input.InputScopeName(Microsoft.UI.Xaml.Input.InputScopeNameValue.EmailSmtpAddress) } } };
            page.Children.Add(SettingRow(Glyph.Person, T("Forscher"), T("Steht in exportierten Dateien als Bearbeiter"), name));
            page.Children.Add(SettingRow("", T("E-Mail"), T("Kontakt in exportierten Dateien"), email));
            var save = Ui.Button(T("Übernehmen"), () =>
            {
                header["researcher"] = name.Text.Trim();
                header["email"] = email.Text.Trim();
                if (Doc.Do("header_update", new { header }) != null) _w.Say(T("Übernommen"));
            }, Glyph.Check);
            save.Margin = new Thickness(0, 4, 0, 0);
            page.Children.Add(save);
        }

        page.Children.Add(Heading(T("Info")));
        var version = Core.Obj("version").S("version");
        var link = new HyperlinkButton { Content = "github.com/d462r8hj/Kintree", NavigateUri = new Uri("https://github.com/d462r8hj/Kintree") };
        page.Children.Add(SettingRow(Glyph.Info, "Kintree", I18n.Tf("Version {} · MIT-Lizenz · kompatibel mit Gramps und GEDCOM", version), link));
        Content = new ScrollViewer { Content = page, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
    }
}
