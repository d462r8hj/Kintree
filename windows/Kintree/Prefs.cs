// Settings of the Windows app: %APPDATA%\Kintree\windows.json (KINTREE_CONFIG_DIR overrides the folder, for tests).
using System.Text.Json;

namespace Kintree;

public sealed class Prefs
{
    public string Lang { get; set; } = "";       // "", "de", "en"
    public string Theme { get; set; } = "";      // "", "Light", "Dark"
    public string? LastFile { get; set; }
    public List<string> Recent { get; set; } = new();
    public int Generations { get; set; } = 4;

    static string Dir => Environment.GetEnvironmentVariable("KINTREE_CONFIG_DIR") is { Length: > 0 } d
        ? d
        : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Kintree");
    static string FilePath => Path.Combine(Dir, "windows.json");

    public static Prefs Load()
    {
        try { return JsonSerializer.Deserialize<Prefs>(File.ReadAllText(FilePath)) ?? new Prefs(); }
        catch { return new Prefs(); }
    }

    public void Save()
    {
        try
        {
            Directory.CreateDirectory(Dir);
            File.WriteAllText(FilePath, JsonSerializer.Serialize(this, new JsonSerializerOptions { WriteIndented = true }));
        }
        catch { }
    }

    public void Remember(string path)
    {
        LastFile = path;
        Recent.RemoveAll(p => string.Equals(p, path, StringComparison.OrdinalIgnoreCase));
        Recent.Insert(0, path);
        if (Recent.Count > 8) Recent.RemoveRange(8, Recent.Count - 8);
        Save();
    }
}
