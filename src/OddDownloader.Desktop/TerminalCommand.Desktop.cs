using System.IO;

namespace OddDownloader.Services;

/// <summary>On Linux and macOS it is a small script in a folder where the terminal looks for programs.</summary>
internal static partial class TerminalCommand
{
    private const string Mark = "# Made by OddDownloader";

    /// <summary>The app as a file that stays: an AppImage is somewhere else each time it runs. Tests put another one here.</summary>
    internal static string? Program { get; set; } = Environment.GetEnvironmentVariable("APPIMAGE") ?? (AppContext.BaseDirectory.Contains(".app/Contents/", StringComparison.Ordinal) ? Environment.ProcessPath : null);

    /// <summary>The first two are where a Mac looks. They can only be written to with Homebrew. The last one is for Linux.</summary>
    internal static string[] Folders { get; set; } =
        [.. OperatingSystem.IsMacOS() ? new[] { "/opt/homebrew/bin", "/usr/local/bin" } : [], Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), ".local", "bin")];

    public static partial bool IsPossible => Program is not null;

    public static partial bool IsOn => Folders.Any(folder => IsOurs(Path.Combine(folder, "odd-downloader")));

    public static partial void Set(bool on)
    {
        foreach (var file in Folders.Select(folder => Path.Combine(folder, "odd-downloader")))
            if (IsOurs(file)) File.Delete(file);
        if (!on || Program is null) return;

        Exception? problem = null;
        foreach (var folder in Folders)
        {
            var file = Path.Combine(folder, "odd-downloader");
            try
            {
                if (folder == Folders[^1]) Directory.CreateDirectory(folder);
                if (!Directory.Exists(folder) || File.Exists(file)) continue;
                File.WriteAllText(file, $"#!/bin/sh\n{Mark}\nexec '{Program.Replace("'", "'\\''")}' cli \"$@\"\n");
                if (!OperatingSystem.IsWindows()) File.SetUnixFileMode(file, (UnixFileMode)0b111_101_101);
                return;
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException) { problem = e; }
        }
        throw new IOException("No folder for it.", problem);
    }

    private static bool IsOurs(string file)
    {
        try { return File.Exists(file) && File.ReadLines(file).Skip(1).FirstOrDefault() == Mark; }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return false; }
    }
}
