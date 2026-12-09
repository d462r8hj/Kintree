// File pickers for an unpackaged WinUI 3 app (they need the window handle).
using Windows.Storage.Pickers;

namespace Kintree;

public static class Pickers
{
    public static readonly string[] TreeFiles = { ".gramps", ".gpkg", ".ged", ".gedcom", ".xml" };

    public static async Task<string?> OpenTreeAsync(MainWindow w)
    {
        var p = new FileOpenPicker { SuggestedStartLocation = PickerLocationId.DocumentsLibrary };
        foreach (var e in TreeFiles) p.FileTypeFilter.Add(e);
        WinRT.Interop.InitializeWithWindow.Initialize(p, w.Hwnd);
        var f = await p.PickSingleFileAsync();
        return f?.Path;
    }

    public static async Task<string?> SaveAsync(MainWindow w, string suggestedName, string extension, string description)
    {
        var p = new FileSavePicker { SuggestedStartLocation = PickerLocationId.DocumentsLibrary, SuggestedFileName = suggestedName };
        p.FileTypeChoices.Add(description, new List<string> { "." + extension.TrimStart('.') });
        WinRT.Interop.InitializeWithWindow.Initialize(p, w.Hwnd);
        var f = await p.PickSaveFileAsync();
        return f?.Path;
    }
}
