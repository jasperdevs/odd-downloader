namespace OddDownloader.Services;

/// <summary>
/// Lets people type "odddownloader" in any new terminal. On Linux and macOS it is a small script in ~/.local/bin. Not a
/// link, because an AppImage is one file that opens the window: the script tells it that somebody is at a terminal.
/// </summary>
internal static class TerminalCommand
{
    static TerminalCommand() => (Program, Folder, Profile) = CommandPlace.Here();

    /// <summary>What the script starts: a file that stays, or null when there is none. Tests put another one here.</summary>
    internal static string? Program { get; set; }

    /// <summary>Tests put others here.</summary>
    internal static string Folder { get; set; }
    internal static string Profile { get; set; }

    private static CommandPlace Place => CommandPlace.AsScript(Program, Folder, Profile);

    /// <summary>False for a copy that has no lasting place, such as one that runs from its source.</summary>
    public static bool IsPossible => Place.IsPossible;
    public static bool IsOn => Place.IsOn;

    /// <summary>True when a new terminal would not find it before a line is added to ~/.zprofile. Only on a Mac.</summary>
    public static bool NeedsProfile => Place.NeedsProfile;
    public static void Set(bool on) => Place.Set(on);

    /// <summary>Adds that line. Only when the person said yes to it.</summary>
    public static void AddToProfile() => Place.AddToProfile();

    /// <summary>After setup and after an update, unless the person turned it off.</summary>
    public static void SetUnlessOff(string dataFolder) => Place.SetUnlessOff(dataFolder);
}
