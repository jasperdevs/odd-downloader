namespace OddDownloader.Services;

/// <summary>
/// Lets people type "odd-downloader" in a terminal. Off until it is turned on in the settings, and gone with the app.
/// </summary>
internal static partial class TerminalCommand
{
    /// <summary>False for a copy that has no lasting place, such as one that runs from its source.</summary>
    public static partial bool IsPossible { get; }

    public static partial bool IsOn { get; }

    /// <summary>Throws an IOException or UnauthorizedAccessException when the system does not let it.</summary>
    public static partial void Set(bool on);
}
