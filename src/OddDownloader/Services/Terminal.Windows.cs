using System.IO;

namespace OddDownloader.Services;

/// <summary>
/// Lets people type "odddownloader" in any new terminal. Setup turns it on, a portable copy leaves it off, and it is
/// gone with the app.
/// </summary>
internal static class TerminalCommand
{
    /// <summary>
    /// A folder of its own in the one of the app, because Windows takes "odddownloader.exe" and "OddDownloader.exe" for
    /// the same file. It stays the same after every update. Tests put another one here, and another key.
    /// </summary>
    internal static string Folder { get; set; } = Path.Combine(Path.TrimEndingDirectorySeparator(AppContext.BaseDirectory), "command");
    internal static string Key { get; set; } = "Environment";

    private static CommandPlace Place => CommandPlace.InPath(Folder, Key);

    /// <summary>False for a copy that has no lasting place, such as one that runs from its source.</summary>
    public static bool IsPossible => Place.IsPossible;
    public static bool IsOn => Place.IsOn;
    public static bool NeedsProfile => Place.NeedsProfile;
    public static void Set(bool on) => Place.Set(on);
    public static void AddToProfile() => Place.AddToProfile();

    /// <summary>After setup and after an update, unless the person turned it off.</summary>
    public static void SetUnlessOff(string dataFolder) => Place.SetUnlessOff(dataFolder);
}
