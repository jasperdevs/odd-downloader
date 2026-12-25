namespace OddDownloader.Services;

/// <summary>
/// Lets people type "odddownloader" in any new terminal. Setup turns it on, a portable copy leaves it off, and it is
/// gone with the app.
/// </summary>
internal static partial class TerminalCommand
{
    public const string Command = AsCommand.Program;

    /// <summary>False for a copy that has no lasting place, such as one that runs from its source.</summary>
    public static partial bool IsPossible { get; }

    public static partial bool IsOn { get; }

    /// <summary>Throws an IOException or UnauthorizedAccessException when the system does not let it.</summary>
    public static partial void Set(bool on);

    /// <summary>True when a new terminal would not find it before a line is added to ~/.zprofile. Only on a Mac.</summary>
    public static partial bool NeedsProfile { get; }

    /// <summary>Adds that line. Only when the person said yes to it.</summary>
    public static partial void AddToProfile();

    /// <summary>After setup and after an update, unless the person turned it off.</summary>
    public static void SetUnlessOff(string dataFolder)
    {
        try
        {
            if (IsPossible && Preferences.Load(dataFolder).Terminal != false)
                Set(true);
        }
        catch (Exception e) when (e is System.IO.IOException or UnauthorizedAccessException or System.Security.SecurityException)
        {
            Log.Write("WARN", "terminal", "The command could not be added.", e);
        }
    }
}
