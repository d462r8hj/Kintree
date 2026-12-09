// English / German texts. German texts are the keys, as in the rest of Kintree.
// English comes from the core's table (core/src/i18n_en.rs, shared with the egui app) and from
// Strings\windows.json (texts only this app shows). Placeholders are "{}" like the core's tf!.
using System.Globalization;
using System.Text.Json;

namespace Kintree;

public static class I18n
{
    static Dictionary<string, string>? _windows;
    static readonly Dictionary<string, string> Cache = new();

    public static bool English { get; private set; }

    /// null / "" = like the system, "de" or "en"
    public static void Use(string? choice)
    {
        English = choice switch
        {
            "en" => true,
            "de" => false,
            _ => !CultureInfo.CurrentUICulture.TwoLetterISOLanguageName.Equals("de", StringComparison.OrdinalIgnoreCase),
        };
        Cache.Clear();
        try { Core.Call("set_lang", new { lang = English ? "en" : "de" }); } catch { }
    }

    static Dictionary<string, string> Windows()
    {
        if (_windows != null) return _windows;
        try
        {
            _windows = JsonSerializer.Deserialize<Dictionary<string, string>>(File.ReadAllText(Path.Combine(AppContext.BaseDirectory, "Strings", "windows.json"))) ?? new();
        }
        catch { _windows = new(); }
        return _windows;
    }

    /// Translate a German text.
    public static string T(string de)
    {
        if (!English || string.IsNullOrEmpty(de)) return de;
        if (Cache.TryGetValue(de, out var hit)) return hit;
        string en;
        if (Windows().TryGetValue(de, out var w)) en = w;
        else
        {
            try { en = Core.Call("tr", new { text = de })?.GetValue<string>() ?? de; }
            catch { en = de; }
        }
        Cache[de] = en;
        return en;
    }

    /// Translate and fill "{}" placeholders in order.
    public static string Tf(string de, params object[] args)
    {
        var text = T(de);
        var sb = new System.Text.StringBuilder();
        int i = 0, pos = 0;
        while (true)
        {
            var at = text.IndexOf("{}", pos, StringComparison.Ordinal);
            if (at < 0) { sb.Append(text, pos, text.Length - pos); break; }
            sb.Append(text, pos, at - pos);
            sb.Append(i < args.Length ? Convert.ToString(args[i], CultureInfo.CurrentCulture) : "");
            i++;
            pos = at + 2;
        }
        return sb.ToString();
    }
}
