using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;

namespace OddDownloader.Services;

internal static partial class AppSystem
{
    public static string ClipboardText()
    {
        // Another program can have it open for a moment.
        for (int i = 0; i < 5; i++)
        {
            try { return System.Windows.Clipboard.ContainsText() ? System.Windows.Clipboard.GetText() : ""; }
            catch (ExternalException) { Thread.Sleep(30); }
        }

        return "";
    }

    public static void Copy(string text)
    {
        LastCopied = text;
        try { System.Windows.Clipboard.SetDataObject(text, true); }
        catch (ExternalException e) { Log.Write("WARN", "clipboard", "Could not copy.", e); }
    }

    public static void Open(string pathOrLink)
    {
        try { using var _ = Process.Start(new ProcessStartInfo(pathOrLink) { UseShellExecute = true }); }
        catch (Exception e) when (e is System.ComponentModel.Win32Exception or IOException or InvalidOperationException) { Log.Write("WARN", "open", "Nothing could open it.", e); }
    }

    public static void ShowInFolder(string path)
    {
        nint item = 0;
        try
        {
            // Not "explorer /select," with the path in a command line: names may have commas and quotes in them.
            if (File.Exists(path) && SHParseDisplayName(path, 0, out item, 0, out _) == 0 && SHOpenFolderAndSelectItems(item, 0, 0, 0) == 0)
                return;
        }
        finally { if (item != 0) Marshal.FreeCoTaskMem(item); }

        if (Path.GetDirectoryName(path) is { } folder && Directory.Exists(folder))
            Open(folder);
    }

    /// <summary>Windows asks first when a place has no Recycle Bin, such as a stick.</summary>
    private static void SendToTrash(string file) => OddSnap.Native.RecycleBin.Send(file);

    /// <summary>The PC does not go to sleep until this is disposed. The screen may.</summary>
    public static IDisposable KeepAwake() => new Awake();

    private sealed class Awake : IDisposable
    {
        private readonly nint _request;

        public Awake()
        {
            var reason = new ReasonContext { Flags = 1, Text = "OddDownloader is downloading" };
            _request = PowerCreateRequest(ref reason);
            if (_request is not (0 or -1))
                PowerSetRequest(_request, 1);
        }

        public void Dispose()
        {
            if (_request is not (0 or -1))
                CloseHandle(_request);
        }
    }

    public static void LetOthersComeToFront() => AllowSetForegroundWindow(-1);

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct ReasonContext { public uint Version; public uint Flags; [MarshalAs(UnmanagedType.LPWStr)] public string Text; }

    [DllImport("kernel32.dll")] private static extern nint PowerCreateRequest(ref ReasonContext reason);
    [DllImport("kernel32.dll")] private static extern bool PowerSetRequest(nint request, int kind);
    [DllImport("kernel32.dll")] private static extern bool CloseHandle(nint handle);
    [DllImport("user32.dll")] private static extern bool AllowSetForegroundWindow(int process);
    [DllImport("shell32.dll", CharSet = CharSet.Unicode)] private static extern int SHParseDisplayName(string name, nint context, out nint item, uint ask, out uint got);
    [DllImport("shell32.dll")] private static extern int SHOpenFolderAndSelectItems(nint folder, uint count, nint items, uint flags);
}
