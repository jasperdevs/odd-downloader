using System.IO;

namespace OddDownloader.Services;

/// <summary>
/// On Linux and macOS it is a small script in ~/.local/bin. Not a link, because the same program opens the window: the
/// script tells it that somebody is at a terminal.
/// </summary>
internal static partial class TerminalCommand
{
    private const string Mark = "# Made by OddDownloader";
    private const string ProfileLine = "export PATH=\"$HOME/.local/bin:$PATH\" " + Mark;

    private static readonly string Home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);

    /// <summary>The app as a file that stays: an AppImage is somewhere else each time it runs. Tests put another one here.</summary>
    internal static string? Program { get; set; } = Environment.GetEnvironmentVariable("APPIMAGE") ?? (IsInstalledOnMac(AppContext.BaseDirectory) ? Environment.ProcessPath : null);

    /// <summary>Tests put others here.</summary>
    internal static string Folder { get; set; } = Path.Combine(Home, ".local", "bin");
    internal static string Profile { get; set; } = Path.Combine(Home, ".zprofile");

    /// <summary>Not while it runs from the disk image, or from where a Mac puts an app that was not moved yet.</summary>
    private static bool IsInstalledOnMac(string folder) => folder.Contains(".app/Contents/", StringComparison.Ordinal)
        && !folder.StartsWith("/Volumes/", StringComparison.Ordinal) && !folder.Contains("/AppTranslocation/", StringComparison.Ordinal);

    private static string File => Path.Combine(Folder, Command);

    public static partial bool IsPossible => Program is not null;

    public static partial bool IsOn => IsOurs(File);

    // Linux looks in ~/.local/bin by itself, once the folder is there.
    public static partial bool NeedsProfile => OperatingSystem.IsMacOS() && !ProfileText().Contains(".local/bin", StringComparison.Ordinal);

    public static partial void Set(bool on)
    {
        if (!on)
        {
            if (IsOurs(File)) System.IO.File.Delete(File);
            var text = ProfileText();
            if (text.Contains(ProfileLine, StringComparison.Ordinal))
                System.IO.File.WriteAllText(Profile, text.Replace(ProfileLine + "\n", "").Replace(ProfileLine, ""));
            return;
        }

        if (Program is null) return;
        Directory.CreateDirectory(Folder);
        if (System.IO.File.Exists(File) && !IsOurs(File)) throw new IOException(File + " is something else already.");
        System.IO.File.WriteAllText(File, $"#!/bin/sh\n{Mark}\nexec '{Program.Replace("'", "'\\''")}' cli \"$@\"\n");
        if (!OperatingSystem.IsWindows()) System.IO.File.SetUnixFileMode(File, (UnixFileMode)0b111_101_101);
    }

    public static partial void AddToProfile()
    {
        var text = ProfileText();
        if (text.Contains(ProfileLine, StringComparison.Ordinal)) return;
        System.IO.File.AppendAllText(Profile, (text.Length > 0 && !text.EndsWith('\n') ? "\n" : "") + ProfileLine + "\n");
    }

    private static string ProfileText()
    {
        try { return System.IO.File.Exists(Profile) ? System.IO.File.ReadAllText(Profile) : ""; }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return ""; }
    }

    private static bool IsOurs(string file)
    {
        try { return System.IO.File.Exists(file) && System.IO.File.ReadLines(file).Skip(1).FirstOrDefault() == Mark; }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return false; }
    }
}
