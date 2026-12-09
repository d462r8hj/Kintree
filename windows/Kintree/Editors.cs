// Edit dialogs (ContentDialog, as Windows apps do for short forms): person, event, place picker.
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using static Kintree.Ui;

namespace Kintree;

public static class Editors
{
    /// Edit names, gender, privacy and – for convenience – birth and death of a person.
    public static async Task EditPersonAsync(XamlRoot root, string handle)
    {
        var detail = Doc.Person(handle);
        if (detail == null) return;
        var p = (JsonObject)detail["person"]!.DeepClone();
        var name = (JsonObject)p["name"]!;
        var surnames = name["surnames"] as JsonArray ?? new JsonArray();
        var primary = surnames.Items().FirstOrDefault(s => s.B("primary")) ?? surnames.Items().FirstOrDefault();

        var first = Field(T("Vornamen"), name.S("first"));
        var call = Field(T("Rufname"), name.S("call"));
        var prefix = Field(T("Präfix"), primary.S("prefix"));
        var surname = Field(T("Nachname"), primary.S("value"));
        var title = Field(T("Titel"), name.S("title"));
        var suffix = Field(T("Namenszusatz"), name.S("suffix"));
        var nick = Field(T("Spitzname"), name.S("nick"));
        var gender = new RadioButtons { Header = T("Geschlecht"), MaxColumns = 3 };
        foreach (var g in Doc.Types.A("genders").Items()) gender.Items.Add(new RadioButton { Content = g.S("label"), Tag = g.S("value") });
        var genderCode = p["gender"]?.GetValue<string>() switch { "Male" => "M", "Female" => "F", _ => "U" };
        gender.SelectedIndex = genderCode switch { "M" => 0, "F" => 1, _ => 2 };
        var priv = new ToggleSwitch { Header = T("Privat"), IsOn = p.B("private"), OnContent = T("Wird beim Export ausgelassen"), OffContent = T("Wird exportiert") };

        JsonNode? Ev(string type) => detail.A("events").Items().FirstOrDefault(e => e.S("type") == type && e.S("role") is "Primary" or "");
        var birth = Ev("Birth");
        var death = Ev("Death");
        var birthDate = DateField(T("Geboren am"), birth?["date"].S("edit") ?? "");
        var birthPlace = PlaceField(T("Geburtsort"), birth.S("place_title"));
        var deathDate = DateField(T("Gestorben am"), death?["date"].S("edit") ?? "");
        var deathPlace = PlaceField(T("Sterbeort"), death.S("place_title"));

        var grid = new Grid { ColumnSpacing = 12, RowSpacing = 12, MinWidth = 520 };
        grid.ColumnDefinitions.Add(new ColumnDefinition());
        grid.ColumnDefinitions.Add(new ColumnDefinition());
        void Put(FrameworkElement e, int row, int col, int span = 1)
        {
            while (grid.RowDefinitions.Count <= row) grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            Grid.SetRow(e, row); Grid.SetColumn(e, col); Grid.SetColumnSpan(e, span);
            grid.Children.Add(e);
        }
        Put(first, 0, 0); Put(call, 0, 1);
        Put(prefix, 1, 0); Put(surname, 1, 1);
        Put(title, 2, 0); Put(suffix, 2, 1);
        Put(nick, 3, 0);
        Put(gender, 4, 0, 2);
        Put(birthDate.Panel, 5, 0); Put(birthPlace, 5, 1);
        Put(deathDate.Panel, 6, 0); Put(deathPlace, 6, 1);
        Put(priv, 7, 0, 2);

        if (!await Dialog(root, T("Person bearbeiten"), grid, T("Speichern"), first)) return;

        name["first"] = first.Text.Trim();
        name["call"] = call.Text.Trim();
        name["title"] = title.Text.Trim();
        name["suffix"] = suffix.Text.Trim();
        name["nick"] = nick.Text.Trim();
        if (primary is JsonObject ps)
        {
            ps["value"] = surname.Text.Trim();
            ps["prefix"] = prefix.Text.Trim();
        }
        else if (surname.Text.Trim().Length > 0)
        {
            surnames.Add(new JsonObject { ["value"] = surname.Text.Trim(), ["prefix"] = prefix.Text.Trim(), ["primary"] = true, ["derivation"] = "", ["connector"] = "" });
            name["surnames"] = surnames;
        }
        var chosen = (gender.SelectedItem as RadioButton)?.Tag as string ?? "U";
        p["gender"] = chosen switch { "M" => "Male", "F" => "Female", _ => "Unknown" };
        p["private"] = priv.IsOn;
        Doc.Do("update", new { kind = "people", @object = p });

        SaveVital(handle, "Birth", birth, birthDate.Box.Text, birthPlace.Text);
        SaveVital(handle, "Death", death, deathDate.Box.Text, deathPlace.Text);
    }

    /// Create, change or leave the birth / death event from the quick fields.
    static void SaveVital(string person, string type, JsonNode? existing, string date, string place)
    {
        date = date.Trim();
        place = place.Trim();
        if (existing == null)
        {
            if (date.Length > 0 || place.Length > 0) Doc.Do("event_add", new { owner = person, type, date, place });
            return;
        }
        if (existing["date"].S("edit") == date && existing.S("place_title") == place) return;
        var ev = (JsonObject)existing["object"]!.DeepClone();
        ev["date"] = Core.Obj("date_parse", new { text = date })["date"]?.DeepClone();
        ev["place"] = place.Length == 0 ? null : JsonValue.Create(Core.Call("place_find_or_add", new { title = place })?.GetValue<string>());
        Doc.Do("update", new { kind = "events", @object = ev });
    }

    /// Edit one event (type, date, place, description, cause, private).
    public static async Task<bool> EditEventAsync(XamlRoot root, JsonNode ev, bool familyEvent = false)
    {
        var obj = (JsonObject)ev["object"]!.DeepClone();
        var types = new JsonArray(Doc.Types.A("events").Items().Where(t => t.B("family") == familyEvent || t.S("value") == obj.S("etype")).Select(t => t.DeepClone()).ToArray());
        var type = Choice(T("Art"), types, obj.S("etype"));
        var date = DateField(T("Datum"), ev["date"].S("edit"));
        var place = PlaceField(T("Ort"), ev.S("place_title"));
        var desc = Field(T("Beschreibung"), obj.S("description"));
        var cause = Field(T("Ursache"), obj.S("cause"));
        var priv = new CheckBox { Content = T("Privat"), IsChecked = obj.B("private") };
        var content = Col(12, type, date.Panel, place, desc, cause, priv);
        content.MinWidth = 420;
        if (!await Dialog(root, T("Ereignis bearbeiten"), content, T("Speichern"), date.Box)) return false;

        obj["etype"] = type.SelectedValue as string ?? obj.S("etype");
        obj["date"] = Core.Obj("date_parse", new { text = date.Box.Text.Trim() })["date"]?.DeepClone();
        var title = place.Text.Trim();
        obj["place"] = title.Length == 0 ? null : JsonValue.Create(Core.Call("place_find_or_add", new { title })?.GetValue<string>());
        obj["description"] = desc.Text.Trim();
        obj["cause"] = cause.Text.Trim();
        obj["private"] = priv.IsChecked == true;
        return Doc.Do("update", new { kind = "events", @object = obj }) != null;
    }

    /// New event for a person or family.
    public static async Task AddEventAsync(XamlRoot root, string owner, bool familyEvent = false)
    {
        var types = new JsonArray(Doc.Types.A("events").Items().Where(t => t.B("family") == familyEvent).Select(t => t.DeepClone()).ToArray());
        var type = Choice(T("Art"), types, familyEvent ? "Marriage" : "Birth");
        var date = DateField(T("Datum"), "");
        var place = PlaceField(T("Ort"), "");
        var desc = Field(T("Beschreibung"), "");
        var content = Col(12, type, date.Panel, place, desc);
        content.MinWidth = 420;
        if (!await Dialog(root, T("Ereignis hinzufügen"), content, T("Hinzufügen"), type)) return;
        var data = Doc.Do("event_add", new { owner, type = type.SelectedValue as string ?? "Birth", date = date.Box.Text.Trim(), place = place.Text.Trim() });
        if (data != null && desc.Text.Trim().Length > 0)
        {
            var obj = (JsonObject)data["object"]!.DeepClone();
            obj["description"] = desc.Text.Trim();
            Doc.Do("update", new { kind = "events", @object = obj });
        }
    }

    /// Free-text date with a live preview of how Kintree reads it ("um 1850", "zwischen 1900 und 1910", "12.3.1890").
    public sealed record DateBox(StackPanel Panel, TextBox Box);

    public static DateBox DateField(string header, string value)
    {
        var box = new TextBox { Header = header, Text = value, PlaceholderText = T("z. B. 12.3.1890, um 1850, vor 1900") };
        var preview = Caption("");
        void Update()
        {
            var t = box.Text.Trim();
            if (t.Length == 0) { preview.Text = ""; return; }
            try
            {
                var d = Core.Obj("date_parse", new { text = t });
                preview.Text = d["date"].S("modifier") == "Text" ? T("Wird als Text gespeichert") : "→ " + d.S("display");
            }
            catch { preview.Text = ""; }
        }
        box.TextChanged += (_, _) => Update();
        Update();
        return new DateBox(Col(4, box, preview), box);
    }

    /// Place by title, with suggestions from the tree; a new title creates a place.
    public static AutoSuggestBox PlaceField(string header, string value)
    {
        var box = new AutoSuggestBox { Header = header, Text = value, PlaceholderText = T("Ort wählen oder neu eingeben") };
        box.TextChanged += (s, a) =>
        {
            if (a.Reason != AutoSuggestionBoxTextChangeReason.UserInput) return;
            var q = s.Text.Trim();
            s.ItemsSource = q.Length == 0 ? null : Doc.List("places", q).Items().Select(p => p.S("label")).Where(l => l.Length > 0).Distinct().Take(10).ToList();
        };
        box.SuggestionChosen += (s, a) => s.Text = a.SelectedItem as string ?? s.Text;
        return box;
    }

    /// Pick a person by name (used by the tools).
    public static AutoSuggestBox PersonField(string header, Action<string?> chosen)
    {
        var box = new AutoSuggestBox { Header = header, PlaceholderText = T("Name eingeben"), QueryIcon = new SymbolIcon(Symbol.Find) };
        box.TextChanged += (s, a) =>
        {
            if (a.Reason != AutoSuggestionBoxTextChangeReason.UserInput) return;
            var q = s.Text.Trim();
            s.ItemsSource = q.Length == 0 ? null : Doc.List("people", q).Items().Take(12).Select(p => new Ui.Option(p.S("handle"), $"{p.S("name")} {p.S("lifespan")}".Trim())).ToList();
            if (q.Length == 0) chosen(null);
        };
        box.SuggestionChosen += (s, a) => { if (a.SelectedItem is Ui.Option o) { s.Text = o.Label; chosen(o.Value); } };
        box.QuerySubmitted += (s, a) =>
        {
            var o = a.ChosenSuggestion as Ui.Option ?? (s.ItemsSource as List<Ui.Option>)?.FirstOrDefault();
            if (o != null) { s.Text = o.Label; chosen(o.Value); }
        };
        return box;
    }
}
