// Main window: menu bar (File, Edit, View, Help), search, navigation, welcome page, toasts,
// keyboard shortcuts, drag and drop, asking to save before closing.
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.WindowsRuntime;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.ApplicationModel.DataTransfer;
using Windows.Graphics.Imaging;
using Windows.Storage.Streams;
using Windows.System;
using static Kintree.Ui;
using DispatcherQueueTimer = Microsoft.UI.Dispatching.DispatcherQueueTimer;

namespace Kintree;

/// A page in the navigation.
public interface IPage
{
    void Refresh();
    /// F2, Del, Ctrl+Shift+N on the page; false when the page has nothing to do.
    bool Edit() => false;
    bool Delete() => false;
    bool AddNew() => false;
}

public sealed partial class MainWindow : Window
{
    public readonly Prefs Prefs = Prefs.Load();
    readonly Dictionary<string, UserControl> _pages = new();
    readonly HashSet<string> _stale = new();
    string _section = "people";
    bool _syncingNav;
    bool _closeConfirmed;
    DispatcherQueueTimer? _toastTimer;

    public IntPtr Hwnd => WinRT.Interop.WindowNative.GetWindowHandle(this);
    public XamlRoot XamlRootOf => Root.XamlRoot;

    static readonly (string Key, string Label, string Glyph)[] Views =
    {
        ("people", "Personen", Glyph.People),
        ("pedigree", "Ahnentafel", Glyph.Pedigree),
        ("descendants", "Nachkommen", Glyph.Descendants),
    };
    static readonly (string Key, string Label, string Glyph)[] Lists =
    {
        ("families", "Familien", Glyph.Family),
        ("events", "Ereignisse", Glyph.Calendar),
        ("places", "Orte", Glyph.Place),
        ("sources", "Quellen", Glyph.Source),
        ("notes", "Notizen", Glyph.Note),
        ("repositories", "Archive", Glyph.Repository),
    };

    public MainWindow()
    {
        InitializeComponent();
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
        AppWindow.Resize(new Windows.Graphics.SizeInt32(1360, 880));
        AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "Assets", "app.ico"));
        I18n.Use(Environment.GetEnvironmentVariable("KINTREE_LANG") ?? Prefs.Lang);
        ApplyTheme(Environment.GetEnvironmentVariable("KINTREE_THEME") ?? Prefs.Theme);

        Doc.Changed += OnDocChanged;
        Doc.SelectionChanged += () => { foreach (var k in _pages.Keys) if (k != _section) _stale.Add(k); };
        Doc.Toast += Say;

        BuildMenu();
        BuildNav();
        AddShortcuts();
        AppWindow.Closing += OnClosing;
        Root.Loaded += async (_, _) => await StartAsync();
    }

    // ---------- start ----------

    async Task StartAsync()
    {
        Doc.ReloadTypes();
        if (App.Demo) Doc.Load("sample");
        else if (App.File != null) OpenPath(App.File);
        else if (Prefs.LastFile is { } last && File.Exists(last)) OpenPath(last, quiet: true);
        if (!Doc.IsOpen) ShowWelcome();
        else ShowSection("people");
        UpdateTitle();
        if (App.Screenshot != null) await CaptureAsync(App.Screenshot);
    }

    public void ShowInBackground()
    {
        AppWindow.Show(false); // shown, but without taking the focus
        SetWindowPos(Hwnd, new IntPtr(1), 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010);
    }

    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr hWnd, IntPtr after, int x, int y, int cx, int cy, uint flags);

    /// --screenshot: KINTREE_VIEW picks the page (people, pedigree, descendants, families, places, tools, settings, welcome, edit).
    async Task CaptureAsync(string path)
    {
        await Task.Delay(600);
        switch (Environment.GetEnvironmentVariable("KINTREE_VIEW") ?? "")
        {
            case "welcome": ShowWelcome(); break;
            case "settings": SelectNav("settings"); break;
            case "edit": SelectNav("people"); _ = (_pages["people"] as IPage)?.Edit(); break;
            case var v when v.Length > 0: SelectNav(v); break;
        }
        await Task.Delay(1800);
        // Mica is transparent for RenderTargetBitmap: paint the base colour for the picture.
        Root.Background = Res("SolidBackgroundFillColorBaseBrush");
        await Task.Delay(300);
        var rtb = new RenderTargetBitmap();
        await rtb.RenderAsync(Root);
        var pixels = await rtb.GetPixelsAsync();
        Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(path))!);
        using var stream = new InMemoryRandomAccessStream();
        var enc = await BitmapEncoder.CreateAsync(BitmapEncoder.PngEncoderId, stream);
        enc.SetPixelData(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied, (uint)rtb.PixelWidth, (uint)rtb.PixelHeight, 96, 96, pixels.ToArray());
        await enc.FlushAsync();
        stream.Seek(0);
        var bytes = new byte[stream.Size];
        using (var reader = new DataReader(stream)) { await reader.LoadAsync((uint)stream.Size); reader.ReadBytes(bytes); }
        await File.WriteAllBytesAsync(path, bytes);
        Application.Current.Exit();
    }

    // ---------- theme and language ----------

    public void ApplyTheme(string theme)
    {
        Ui.Theme = theme switch { "Light" => ElementTheme.Light, "Dark" => ElementTheme.Dark, _ => ElementTheme.Default };
        if (Content is FrameworkElement fe) fe.RequestedTheme = Ui.Theme;
    }

    public void SetTheme(string theme)
    {
        Prefs.Theme = theme;
        Prefs.Save();
        ApplyTheme(theme);
        // pages built in code took their colours when they were made: build them again
        _pages.Clear();
        _stale.Clear();
        if (Welcome.Visibility == Visibility.Visible) ShowWelcome();
        else ShowSection("settings");
    }

    /// Language changed: rebuild everything that shows text.
    public void SetLanguage(string lang)
    {
        Prefs.Lang = lang;
        Prefs.Save();
        I18n.Use(lang);
        Doc.ReloadTypes();
        BuildMenu();
        BuildNav();
        _pages.Clear();
        _stale.Clear();
        if (Welcome.Visibility == Visibility.Visible) ShowWelcome();
        else ShowSection("settings");
        UpdateTitle();
    }

    // ---------- menu ----------

    void BuildMenu()
    {
        Menu.Items.Clear();
        var file = new MenuBarItem { Title = T("Datei") };
        file.Items.Add(MenuItem("Neuer Stammbaum", NewTree, Glyph.New, "Ctrl+N"));
        file.Items.Add(MenuItem("Öffnen …", () => _ = OpenDialogAsync(), Glyph.Open, "Ctrl+O"));
        var recent = new MenuFlyoutSubItem { Text = T("Zuletzt geöffnet") };
        foreach (var r in Prefs.Recent.Where(File.Exists))
        {
            var path = r;
            recent.Items.Add(new MenuFlyoutItem { Text = Path.GetFileName(r) }.Also(i => { ToolTipService.SetToolTip(i, r); i.Click += async (_, _) => { if (await ConfirmDiscardAsync()) OpenPath(path); }; }));
        }
        recent.IsEnabled = recent.Items.Count > 0;
        file.Items.Add(recent);
        file.Items.Add(new MenuFlyoutSeparator());
        file.Items.Add(MenuItem("Speichern", () => _ = SaveAsync(false), Glyph.Save, "Ctrl+S"));
        file.Items.Add(MenuItem("Speichern unter …", () => _ = SaveAsync(true), null, "Ctrl+Shift+S"));
        file.Items.Add(MenuItem("Exportieren …", () => _ = ExportAsync(), Glyph.Export, "Ctrl+E"));
        file.Items.Add(new MenuFlyoutSeparator());
        file.Items.Add(MenuItem("Beispiel-Stammbaum öffnen", () => _ = OpenSampleAsync(), null));
        file.Items.Add(new MenuFlyoutSeparator());
        file.Items.Add(MenuItem("Beenden", Close, null, "Alt+F4"));
        Menu.Items.Add(file);

        var edit = new MenuBarItem { Title = T("Bearbeiten") };
        edit.Items.Add(MenuItem("Rückgängig", Doc.Undo, Glyph.Undo, "Ctrl+Z"));
        edit.Items.Add(MenuItem("Wiederholen", Doc.Redo, Glyph.Redo, "Ctrl+Y"));
        edit.Items.Add(new MenuFlyoutSeparator());
        edit.Items.Add(MenuItem("Neue Person", AddNew, Glyph.Add, "Ctrl+Shift+N"));
        edit.Items.Add(MenuItem("Bearbeiten …", EditCurrent, Glyph.Edit, "F2"));
        edit.Items.Add(MenuItem("Löschen", DeleteCurrent, Glyph.Delete, "Entf"));
        edit.Items.Add(new MenuFlyoutSeparator());
        edit.Items.Add(MenuItem("Suchen", FocusSearch, Glyph.Search, "Ctrl+F"));
        Menu.Items.Add(edit);

        var view = new MenuBarItem { Title = T("Ansicht") };
        int n = 1;
        foreach (var (key, label, glyph) in Views.Concat(Lists))
        {
            var k = key;
            view.Items.Add(MenuItem(label, () => SelectNav(k), glyph, n <= 9 ? $"Ctrl+{n}" : null));
            n++;
        }
        view.Items.Add(new MenuFlyoutSeparator());
        view.Items.Add(MenuItem("Werkzeuge", () => SelectNav("tools"), Glyph.Tools));
        view.Items.Add(MenuItem("Aktualisieren", Refresh, null, "F5"));
        view.Items.Add(MenuItem("Vollbild", ToggleFullScreen, Glyph.FullScreen, "F11"));
        Menu.Items.Add(view);

        var help = new MenuBarItem { Title = T("Hilfe") };
        help.Items.Add(MenuItem("Tastenkürzel", () => _ = ShowShortcutsAsync(), Glyph.Help, "F1"));
        help.Items.Add(MenuItem("Kintree auf GitHub", () => _ = Launcher.LaunchUriAsync(new Uri("https://github.com/d462r8hj/Kintree")), Glyph.Link));
        help.Items.Add(MenuItem("Über Kintree", () => _ = AboutAsync(), Glyph.Info));
        Menu.Items.Add(help);

        Search.PlaceholderText = T("Personen suchen (Strg+F)");
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(Search, T("Personen suchen"));
    }

    /// Menu entry; the shortcut itself is registered on the window (AddShortcuts) so it works with the menu closed.
    static MenuFlyoutItem MenuItem(string label, Action onClick, string? glyph, string? shortcut = null)
    {
        var i = new MenuFlyoutItem { Text = T(label) };
        if (glyph != null) i.Icon = Icon(glyph);
        if (shortcut != null) i.KeyboardAcceleratorTextOverride = Localize(shortcut);
        i.Click += (_, _) => onClick();
        return i;
    }

    static string Localize(string shortcut) => I18n.English ? shortcut.Replace("Entf", "Del") : shortcut.Replace("Ctrl", "Strg").Replace("Shift", "Umschalt");

    void AddShortcuts()
    {
        void Add(VirtualKey key, VirtualKeyModifiers mod, Action action, bool notInText = false)
        {
            var a = new Microsoft.UI.Xaml.Input.KeyboardAccelerator { Key = key, Modifiers = mod };
            a.Invoked += (_, e) =>
            {
                if (notInText && TypingIn(Root.XamlRoot)) return; // the text field handles it
                e.Handled = true;
                action();
            };
            Root.KeyboardAccelerators.Add(a);
        }
        const VirtualKeyModifiers C = VirtualKeyModifiers.Control, S = VirtualKeyModifiers.Shift, N = VirtualKeyModifiers.None;
        Add(VirtualKey.N, C, NewTree);
        Add(VirtualKey.O, C, () => _ = OpenDialogAsync());
        Add(VirtualKey.S, C, () => _ = SaveAsync(false));
        Add(VirtualKey.S, C | S, () => _ = SaveAsync(true));
        Add(VirtualKey.E, C, () => _ = ExportAsync());
        Add(VirtualKey.Z, C, Doc.Undo, notInText: true);
        Add(VirtualKey.Y, C, Doc.Redo, notInText: true);
        Add(VirtualKey.Z, C | S, Doc.Redo, notInText: true);
        Add(VirtualKey.N, C | S, AddNew);
        Add(VirtualKey.F2, N, EditCurrent);
        Add(VirtualKey.Delete, N, DeleteCurrent, notInText: true);
        Add(VirtualKey.F, C, FocusSearch);
        Add(VirtualKey.F5, N, Refresh);
        Add(VirtualKey.F11, N, ToggleFullScreen);
        Add(VirtualKey.F1, N, () => _ = ShowShortcutsAsync());
        Add(VirtualKey.Escape, N, () => { if (AppWindow.Presenter.Kind == AppWindowPresenterKind.FullScreen) ToggleFullScreen(); });
        var all = Views.Concat(Lists).ToArray();
        for (int i = 0; i < all.Length && i < 9; i++)
        {
            var key = all[i].Key;
            Add(VirtualKey.Number1 + i, C, () => SelectNav(key));
        }
        Root.KeyboardAcceleratorPlacementMode = Microsoft.UI.Xaml.Input.KeyboardAcceleratorPlacementMode.Hidden;
    }

    async Task ShowShortcutsAsync()
    {
        var rows = new (string Keys, string What)[]
        {
            ("Ctrl+N", "Neuer Stammbaum"), ("Ctrl+O", "Öffnen …"), ("Ctrl+S", "Speichern"), ("Ctrl+Shift+S", "Speichern unter …"),
            ("Ctrl+E", "Exportieren …"), ("Ctrl+Z", "Rückgängig"), ("Ctrl+Y", "Wiederholen"), ("Ctrl+Shift+N", "Neue Person"),
            ("F2", "Bearbeiten …"), ("Entf", "Löschen"), ("Ctrl+F", "Suchen"), ("Ctrl+1 … 9", "Ansicht wechseln"),
            ("F5", "Aktualisieren"), ("F11", "Vollbild"), ("F1", "Tastenkürzel"),
        };
        var g = new Grid { ColumnSpacing = 24, RowSpacing = 6 };
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        for (int i = 0; i < rows.Length; i++)
        {
            g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            var k = Text(Localize(rows[i].Keys), "BodyStrongTextBlockStyle");
            var w = Text(T(rows[i].What));
            Grid.SetRow(k, i); Grid.SetRow(w, i); Grid.SetColumn(w, 1);
            g.Children.Add(k); g.Children.Add(w);
        }
        await new ContentDialog { XamlRoot = Root.XamlRoot, Title = T("Tastenkürzel"), Content = g, CloseButtonText = T("Schließen"), DefaultButton = ContentDialogButton.Close }.ShowAsync();
    }

    async Task AboutAsync()
    {
        var version = Core.Obj("version").S("version");
        var text = Col(8,
            Text(Tf("Version {}", version)),
            Text(T("Freie Ahnenforschung, kompatibel mit Gramps, Gramps Web und GEDCOM.")),
            Caption("MIT License"));
        await new ContentDialog { XamlRoot = Root.XamlRoot, Title = "Kintree", Content = text, CloseButtonText = T("Schließen") }.ShowAsync();
    }

    static string Tf(string de, params object[] a) => I18n.Tf(de, a);

    // ---------- navigation ----------

    void BuildNav()
    {
        _syncingNav = true;
        Nav.MenuItems.Clear();
        Nav.FooterMenuItems.Clear();
        Nav.MenuItems.Add(new NavigationViewItemHeader { Content = T("Ansichten") });
        foreach (var (key, label, glyph) in Views) Nav.MenuItems.Add(NavItem(key, label, glyph));
        Nav.MenuItems.Add(new NavigationViewItemHeader { Content = T("Listen") });
        foreach (var (key, label, glyph) in Lists) Nav.MenuItems.Add(NavItem(key, label, glyph));
        Nav.FooterMenuItems.Add(NavItem("tools", "Werkzeuge", Glyph.Tools));
        // the settings entry exists once the NavigationView has its template
        void Name() { if (Nav.SettingsItem is NavigationViewItem s) s.Content = T("Einstellungen"); }
        Name();
        Nav.Loaded += (_, _) => Name();
        _syncingNav = false;
        UpdateCounts();
    }

    static NavigationViewItem NavItem(string key, string label, string glyph) => new() { Content = T(label), Tag = key, Icon = Icon(glyph) };

    void UpdateCounts()
    {
        foreach (var item in Nav.MenuItems.OfType<NavigationViewItem>())
        {
            var key = item.Tag as string ?? "";
            if (key is "pedigree" or "descendants") continue;
            var n = Doc.Count(key);
            item.InfoBadge = null;
            var label = Views.Concat(Lists).First(v => v.Key == key).Label;
            item.Content = T(label);
            Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(item, $"{T(label)} ({n})");
            ToolTipService.SetToolTip(item, $"{T(label)} ({n})");
        }
    }

    public void SelectNav(string key)
    {
        if (!Doc.IsOpen && key != "settings") return;
        if (key == "settings") { Nav.SelectedItem = Nav.SettingsItem; return; }
        var item = Nav.MenuItems.Concat(Nav.FooterMenuItems).OfType<NavigationViewItem>().FirstOrDefault(i => (i.Tag as string) == key);
        if (item != null) Nav.SelectedItem = item;
    }

    void Nav_SelectionChanged(NavigationView sender, NavigationViewSelectionChangedEventArgs args)
    {
        if (_syncingNav) return;
        var key = args.IsSettingsSelected ? "settings" : (args.SelectedItem as NavigationViewItem)?.Tag as string;
        if (key != null) ShowSection(key);
    }

    public void ShowSection(string key)
    {
        Welcome.Visibility = Visibility.Collapsed;
        Nav.Visibility = Visibility.Visible;
        _section = key;
        if (!_pages.TryGetValue(key, out var page))
        {
            page = key switch
            {
                "people" => new PeoplePage(this),
                "pedigree" => new PedigreePage(this),
                "descendants" => new DescendantsPage(this),
                "tools" => new ToolsPage(this),
                "settings" => new SettingsPage(this),
                _ => new ListPage(this, key),
            };
            _pages[key] = page;
        }
        else if (_stale.Remove(key)) (page as IPage)?.Refresh();
        Host.Content = page;
        // keep the navigation in step when the section was chosen by shortcut or code
        _syncingNav = true;
        if (key == "settings") Nav.SelectedItem = Nav.SettingsItem;
        else Nav.SelectedItem = Nav.MenuItems.Concat(Nav.FooterMenuItems).OfType<NavigationViewItem>().FirstOrDefault(i => (i.Tag as string) == key);
        _syncingNav = false;
    }

    /// Show a person on the people page.
    public void OpenPerson(string handle)
    {
        Doc.Select(handle);
        if (_section != "people") SelectNav("people");
        else (Host.Content as IPage)?.Refresh();
    }

    void OnDocChanged()
    {
        foreach (var k in _pages.Keys) if (k != _section) _stale.Add(k);
        if (Host.Content is IPage p) p.Refresh();
        UpdateTitle();
        UpdateCounts();
    }

    void Refresh()
    {
        if (Host.Content is IPage p) p.Refresh();
    }

    void EditCurrent() { if (Doc.IsOpen) (Host.Content as IPage)?.Edit(); }
    void DeleteCurrent() { if (Doc.IsOpen) (Host.Content as IPage)?.Delete(); }

    void AddNew()
    {
        if (!Doc.IsOpen) return;
        if (Host.Content is IPage p && _section != "people" && p.AddNew()) return;
        var data = Doc.Do("person_add", new { });
        if (data?["summary"] is { } s) { OpenPerson(s.S("handle")); _ = (_pages["people"] as IPage)?.Edit(); }
    }

    void UpdateTitle()
    {
        var name = Doc.IsOpen ? Doc.FileName : "";
        var dirty = Doc.IsOpen && Doc.Dirty ? " •" : "";
        TitleText.Text = name.Length > 0 ? $"{name}{dirty} – Kintree" : "Kintree";
        Title = TitleText.Text;
    }

    void FocusSearch()
    {
        if (!Doc.IsOpen) return;
        Search.Focus(FocusState.Keyboard);
    }

    void ToggleFullScreen()
    {
        AppWindow.SetPresenter(AppWindow.Presenter.Kind == AppWindowPresenterKind.FullScreen ? AppWindowPresenterKind.Default : AppWindowPresenterKind.FullScreen);
    }

    // ---------- search ----------

    sealed record Hit(string Handle, string Text)
    {
        public override string ToString() => Text;
    }

    void Search_TextChanged(AutoSuggestBox sender, AutoSuggestBoxTextChangedEventArgs args)
    {
        if (args.Reason != AutoSuggestionBoxTextChangeReason.UserInput || !Doc.IsOpen) return;
        var q = sender.Text.Trim();
        sender.ItemsSource = q.Length == 0 ? null : Doc.List("people", q).Items().Take(12)
            .Select(p => new Hit(p.S("handle"), p.S("lifespan").Length > 0 ? $"{p.S("name")} ({p.S("lifespan")})" : p.S("name"))).ToList();
    }

    void Search_SuggestionChosen(AutoSuggestBox sender, AutoSuggestBoxSuggestionChosenEventArgs args)
    {
        if (args.SelectedItem is Hit h) sender.Text = h.Text;
    }

    void Search_QuerySubmitted(AutoSuggestBox sender, AutoSuggestBoxQuerySubmittedEventArgs args)
    {
        var hit = args.ChosenSuggestion as Hit ?? (sender.ItemsSource as List<Hit>)?.FirstOrDefault();
        if (hit == null) return;
        OpenPerson(hit.Handle);
        sender.Text = "";
        sender.ItemsSource = null;
    }

    // ---------- files ----------

    public void ShowWelcome()
    {
        Welcome.Children.Clear();
        Welcome.Children.Add(new WelcomeView(this));
        Welcome.Visibility = Visibility.Visible;
        Nav.Visibility = Visibility.Collapsed;
    }

    /// Ask before an unsaved tree is replaced. True = go ahead.
    public async Task<bool> ConfirmDiscardAsync()
    {
        if (!Doc.IsOpen || !Doc.Dirty) return true;
        var r = await Ask(Root.XamlRoot, T("Änderungen speichern?"), Tf("„{}“ hat ungesicherte Änderungen.", Doc.FileName), T("Speichern"), T("Nicht speichern"));
        if (r == ContentDialogResult.Primary) return await SaveAsync(false);
        return r == ContentDialogResult.Secondary;
    }

    public async void NewTree()
    {
        if (!await ConfirmDiscardAsync()) return;
        if (Doc.Load("new"))
        {
            AfterOpen();
            OpenPerson(Doc.Info.S("home"));
            _ = (_pages["people"] as IPage)?.Edit();
        }
    }

    public async Task OpenSampleAsync()
    {
        if (!await ConfirmDiscardAsync()) return;
        if (Doc.Load("sample")) AfterOpen();
    }

    public async Task OpenDialogAsync()
    {
        if (!await ConfirmDiscardAsync()) return;
        var path = await Pickers.OpenTreeAsync(this);
        if (path != null) OpenPath(path);
    }

    public void OpenPath(string path, bool quiet = false)
    {
        if (!Doc.Load("open", new { path }))
        {
            if (quiet) Prefs.LastFile = null;
            return;
        }
        // only .gramps files are saved back in place; others get "Save as"
        if (Doc.Path.Length > 0) Prefs.Remember(path);
        else { Prefs.Recent.Remove(path); Prefs.Recent.Insert(0, path); Prefs.Save(); }
        AfterOpen();
        if (!quiet) Say(Tf("„{}“ geöffnet: {} Personen, {} Familien", Path.GetFileName(path), Doc.Count("people"), Doc.Count("families")));
    }

    void AfterOpen()
    {
        _pages.Clear();
        _stale.Clear();
        BuildMenu();
        ShowSection("people");
        UpdateTitle();
        UpdateCounts();
    }

    public async Task<bool> SaveAsync(bool ask)
    {
        if (!Doc.IsOpen) return false;
        string? path = ask || Doc.Path.Length == 0 ? null : Doc.Path;
        if (path == null)
        {
            var name = string.IsNullOrWhiteSpace(Doc.FileName) ? T("Stammbaum") : Doc.FileName;
            path = await Pickers.SaveAsync(this, name, "gramps", T("Gramps-Stammbaum"));
            if (path == null) return false;
        }
        if (Doc.Do("save", new { path }) == null) return false;
        Prefs.Remember(path);
        UpdateTitle();
        Say(Tf("Gesichert: {}", path));
        return true;
    }

    async Task ExportAsync()
    {
        if (!Doc.IsOpen) return;
        var formats = new List<Ui.Option>
        {
            new("ged", T("GEDCOM (.ged)")), new("gramps", T("Gramps (.gramps)")), new("gpkg", T("Gramps-Paket mit Medien (.gpkg)")),
            new("xml", T("Gramps XML (.gramps.xml)")), new("csv", T("Tabelle (.csv)")),
        };
        var kind = new ComboBox { Header = T("Format"), ItemsSource = formats, SelectedIndex = 0, HorizontalAlignment = HorizontalAlignment.Stretch };
        var priv = new CheckBox { Content = T("Private Einträge weglassen") };
        var living = new CheckBox { Content = T("Lebende Personen schützen"), IsChecked = true };
        var content = Col(12, kind, priv, living, Caption(T("Gespeichert wird immer der ganze Stammbaum; die Filter gelten nur für den Export.")));
        if (!await Dialog(Root.XamlRoot, T("Exportieren"), content, T("Exportieren …"))) return;
        var f = (Ui.Option)kind.SelectedItem;
        var ext = Doc.Types.A("export").Items().FirstOrDefault(e => e.S("value") == f.Value).S("extension");
        var name = string.IsNullOrWhiteSpace(Doc.FileName) ? T("Stammbaum") : Doc.FileName;
        var path = await Pickers.SaveAsync(this, name, ext, f.Label);
        if (path == null) return;
        try
        {
            Core.Call("export", new { path, kind = f.Value, exclude_private = priv.IsChecked == true, protect_living = living.IsChecked == true });
            Say(Tf("Exportiert: {}", path));
        }
        catch (CoreException e) { Say(e.Message, false); }
    }

    async void OnClosing(AppWindow sender, AppWindowClosingEventArgs args)
    {
        if (_closeConfirmed || !Doc.IsOpen || !Doc.Dirty) return;
        args.Cancel = true;
        if (await ConfirmDiscardAsync())
        {
            _closeConfirmed = true;
            Close();
        }
    }

    // ---------- drag and drop ----------

    void Root_DragOver(object sender, DragEventArgs e)
    {
        if (e.DataView.Contains(StandardDataFormats.StorageItems))
        {
            e.AcceptedOperation = DataPackageOperation.Copy;
            e.DragUIOverride.Caption = T("Stammbaum öffnen");
        }
    }

    async void Root_Drop(object sender, DragEventArgs e)
    {
        if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return;
        var items = await e.DataView.GetStorageItemsAsync();
        var file = items.Select(i => i.Path).FirstOrDefault(p => Pickers.TreeFiles.Any(x => p.EndsWith(x, StringComparison.OrdinalIgnoreCase)));
        if (file == null) { Say(T("Bitte eine .gramps-, .gpkg- oder .ged-Datei ablegen."), false); return; }
        if (await ConfirmDiscardAsync()) OpenPath(file);
    }

    // ---------- toast ----------

    public void Say(string text, bool ok = true)
    {
        ToastText.Text = text;
        ToastIcon.Glyph = ok ? Glyph.Check : "";
        ToastIcon.Foreground = ok ? Res("SystemFillColorSuccessBrush") : Res("SystemFillColorCriticalBrush");
        ToastBar.Visibility = Visibility.Visible;
        Microsoft.UI.Xaml.Automation.Peers.FrameworkElementAutomationPeer.FromElement(ToastText)?
            .RaiseNotificationEvent(Microsoft.UI.Xaml.Automation.Peers.AutomationNotificationKind.Other,
                Microsoft.UI.Xaml.Automation.Peers.AutomationNotificationProcessing.ImportantMostRecent, text, "toast");
        _toastTimer?.Stop();
        _toastTimer = DispatcherQueue.CreateTimer();
        _toastTimer.Interval = TimeSpan.FromSeconds(ok ? 3 : 6);
        _toastTimer.Tick += (t, _) => { ToastBar.Visibility = Visibility.Collapsed; t.Stop(); };
        _toastTimer.Start();
    }
}

static class Extensions
{
    public static T Also<T>(this T t, Action<T> a) { a(t); return t; }
}
