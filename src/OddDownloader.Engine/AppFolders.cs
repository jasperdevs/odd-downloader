namespace OddDownloader.Engine;

/// <summary>Where OddDownloader keeps its own things. ODDDOWNLOADER_DATA moves all of it, for tests and portable use.</summary>
public static class AppFolders
{
    public static string Data { get; } = FindData();

    public static string Tools => Path.Combine(Data, "tools");

    private static string FindData()
    {
        var moved = Environment.GetEnvironmentVariable("ODDDOWNLOADER_DATA");
        if (!string.IsNullOrWhiteSpace(moved)) return Path.GetFullPath(moved);
        // On Windows not the folder the app is installed to (LocalAppData\OddDownloader): that one is emptied with the app.
        if (OperatingSystem.IsWindows()) return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "OddDownloaderData");
        if (OperatingSystem.IsMacOS()) return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Library", "Application Support", "OddDownloader");
        return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "OddDownloader");
    }

    /// <summary>The folder that was chosen in the app, or the Downloads folder.</summary>
    public static string Chosen
    {
        get
        {
            try
            {
                using var settings = System.Text.Json.JsonDocument.Parse(File.ReadAllText(Path.Combine(Data, "settings.json")));
                return settings.RootElement.TryGetProperty("folder", out var folder) && folder.GetString() is { Length: > 0 } path && Path.IsPathFullyQualified(path) ? path : Downloads;
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException or System.Text.Json.JsonException or InvalidOperationException) { return Downloads; }
        }
    }

    /// <summary>The Downloads folder of the system, wherever the person has put it.</summary>
    public static string Downloads
    {
        get
        {
            var home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
            if (OperatingSystem.IsWindows() && WindowsDownloads() is { } known) return known;
            if (OperatingSystem.IsLinux() && LinuxDownloads(home) is { } named) return named;
            return Path.Combine(home, "Downloads");
        }
    }

    private static string? WindowsDownloads()
    {
        if (!OperatingSystem.IsWindows()) return null;
        return SHGetKnownFolderPath(new Guid("374DE290-123F-4565-9164-39C4925E467B"), 0, 0, out var path) == 0 && Directory.Exists(path) ? path : null;
    }

    private static string? LinuxDownloads(string home)
    {
        try
        {
            var config = Environment.GetEnvironmentVariable("XDG_CONFIG_HOME") is { Length: > 0 } set ? set : Path.Combine(home, ".config");
            var line = File.ReadLines(Path.Combine(config, "user-dirs.dirs")).FirstOrDefault(l => l.StartsWith("XDG_DOWNLOAD_DIR=", StringComparison.Ordinal));
            var path = line?.Split('=', 2)[1].Trim('"').Replace("$HOME", home);
            return path is { Length: > 1 } && path.TrimEnd('/') != home ? path : null;
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return null; }
    }

    [System.Runtime.InteropServices.DllImport("shell32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode, ExactSpelling = true)]
    private static extern int SHGetKnownFolderPath([System.Runtime.InteropServices.MarshalAs(System.Runtime.InteropServices.UnmanagedType.LPStruct)] Guid folder, uint flags, nint token, [System.Runtime.InteropServices.MarshalAs(System.Runtime.InteropServices.UnmanagedType.LPWStr)] out string path);
}
