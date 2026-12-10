// Bridge to the Rust core (kintree_core.dll, see core/include/kintree.h and docs/core-api.md):
// one JSON request in, one JSON reply out.
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Kintree;

public sealed class CoreException(string message) : Exception(message);

public static class Core
{
    [DllImport("kintree_core", CallingConvention = CallingConvention.Cdecl)]
    static extern IntPtr kt_call(byte[] utf8Json);

    [DllImport("kintree_core", CallingConvention = CallingConvention.Cdecl)]
    static extern void kt_free(IntPtr reply);

    static readonly JsonSerializerOptions Options = new() { PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower };

    /// Sends `{"cmd": cmd, ...args}` (args: anonymous object or JsonObject) and returns the `data` of the reply.
    public static JsonNode? Call(string cmd, object? args = null)
    {
        var req = args switch
        {
            null => new JsonObject(),
            JsonObject o => (JsonObject)o.DeepClone(),
            _ => JsonSerializer.SerializeToNode(args, Options) as JsonObject ?? new JsonObject(),
        };
        req["cmd"] = cmd;
        var bytes = Encoding.UTF8.GetBytes(req.ToJsonString() + "\0");
        var ptr = kt_call(bytes);
        if (ptr == IntPtr.Zero) throw new CoreException("No reply from the core");
        string reply;
        try { reply = Marshal.PtrToStringUTF8(ptr) ?? ""; }
        finally { kt_free(ptr); }
        var root = JsonNode.Parse(reply) as JsonObject ?? throw new CoreException("Invalid reply from the core");
        if (root["ok"]?.GetValue<bool>() == true) return root["data"];
        throw new CoreException(root["error"]?.GetValue<string>() ?? "Unknown error");
    }

    public static JsonArray Array(string cmd, object? args = null) => Call(cmd, args) as JsonArray ?? new JsonArray();
    public static JsonObject Obj(string cmd, object? args = null) => Call(cmd, args) as JsonObject ?? new JsonObject();
}

/// Small helpers to read JSON replies.
public static class J
{
    public static string S(this JsonNode? n, string key) => n?[key] is JsonValue v && v.TryGetValue<string>(out var s) ? s : "";
    public static bool B(this JsonNode? n, string key) => n?[key] is JsonValue v && v.TryGetValue<bool>(out var b) && b;
    public static long L(this JsonNode? n, string key) => n?[key] is JsonValue v && v.TryGetValue<long>(out var l) ? l : 0;
    public static JsonArray A(this JsonNode? n, string key) => n?[key] as JsonArray ?? new JsonArray();
    public static IEnumerable<JsonNode> Items(this JsonArray a) => a.Where(x => x != null).Select(x => x!);
}
