using System.Diagnostics;
using System.IO;
using OddSnap.Toolkit;

namespace OddDownloader.Services;

internal static partial class AppSystem
{
    public static string ClipboardText()
    {
        try { return Clipboards.Wait(Clipboards.GetText) ?? ""; }
        catch (Exception e) when (e is PlatformNotSupportedException or TimeoutException or InvalidOperationException) { return ""; }
    }

    public static void Copy(string text)
    {
        LastCopied = text;
        _ = Clipboards.SetText(text);
    }

    public static void Open(string pathOrLink)
    {
        try
        {
            var start = new ProcessStartInfo(OperatingSystem.IsMacOS() ? "/usr/bin/open" : "xdg-open") { UseShellExecute = false };
            start.ArgumentList.Add(pathOrLink); // always a whole path or a link, so never read as an option
            using var _ = Process.Start(start);
        }
        catch (Exception e) when (e is System.ComponentModel.Win32Exception or IOException or InvalidOperationException) { Log.Write("WARN", "open", "Nothing could open it.", e); }
    }

    public static void ShowInFolder(string path)
    {
        if (File.Exists(path))
            OddSnap.Toolkit.Desktop.Current.ShowInFolder(path);
        else if (Path.GetDirectoryName(path) is { } folder && Directory.Exists(folder))
            Open(folder);
    }

    private static void SendToTrash(string file) => OddSnap.Toolkit.Desktop.Current.MoveToTrash(file);

    public static IDisposable KeepAwake() => OddSnap.Toolkit.Desktop.Current.KeepAwake("OddDownloader is downloading");

    public static void LetOthersComeToFront() { }
}
