// The open family tree as the window sees it: thin wrapper over the core's JSON commands,
// with change notifications for the pages and the currently selected person.
using System.Text.Json.Nodes;

namespace Kintree;

public static class Doc
{
    public static JsonObject Info { get; private set; } = new();
    public static JsonObject Types { get; private set; } = new();
    public static string? Selected { get; private set; }

    /// The tree changed (edit, undo, open …).
    public static event Action? Changed;
    /// Another person was selected.
    public static event Action? SelectionChanged;
    /// Short message for the status toast (text, ok).
    public static event Action<string, bool>? Toast;

    /// A tree was created, opened or loaded (before that the window shows the welcome page).
    public static bool IsOpen { get; private set; }
    public static bool Dirty => Info.B("dirty");
    public static string FileName => Info.S("file_name");
    public static string Path => Info.S("path");
    public static long Count(string kind) => Info["counts"]?[kind]?.GetValue<long>() ?? 0;

    public static void Say(string text, bool ok = true) => Toast?.Invoke(text, ok);

    public static void ReloadTypes()
    {
        Types = Core.Obj("types");
    }

    static void Update(JsonNode? info, bool changed = true)
    {
        if (info is JsonObject o && o["counts"] != null) Info = o;
        else Info = Core.Obj("info");
        if (Selected != null && !Exists(Selected)) Selected = null;
        Selected ??= Info.S("home") is { Length: > 0 } h ? h : null;
        if (changed) Changed?.Invoke();
    }

    public static bool Exists(string handle)
    {
        try { Core.Call("get", new { kind = "people", handle }); return true; }
        catch { return false; }
    }

    public static void Select(string? handle)
    {
        if (handle == Selected) return;
        Selected = handle;
        SelectionChanged?.Invoke();
    }

    /// Runs a changing command and refreshes; errors become a toast. Returns the command's data.
    public static JsonNode? Do(string cmd, object? args = null)
    {
        try
        {
            var data = Core.Call(cmd, args);
            Update(null);
            return data;
        }
        catch (CoreException e)
        {
            Say(e.Message, false);
            return null;
        }
    }

    public static bool Load(string cmd, object? args = null)
    {
        try
        {
            Update(Core.Call(cmd, args), changed: false);
            IsOpen = true;
            Selected = Info.S("home") is { Length: > 0 } h ? h : null;
            Changed?.Invoke();
            SelectionChanged?.Invoke();
            return true;
        }
        catch (CoreException e)
        {
            Say(e.Message, false);
            return false;
        }
    }

    public static JsonObject? Person(string handle)
    {
        try { return Core.Obj("person", new { handle }); }
        catch { return null; }
    }

    public static JsonArray List(string kind, string query = "") => Core.Array("list", new { kind, query });

    public static string Label(JsonArray list, string value)
        => list.Items().FirstOrDefault(o => o.S("value") == value) is { } o ? o.S("label") : value;

    public static void Undo() { if (Info.B("can_undo")) Do("undo"); }
    public static void Redo() { if (Info.B("can_redo")) Do("redo"); }
}
