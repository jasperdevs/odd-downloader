using OddSnap.Helpers;
using static OddDownloader.UI.Parts;

namespace OddDownloader.UI;

/// <summary>The icon next to the clock while downloads go on without the window. How it gets there is up to the system.</summary>
internal sealed partial class TrayIcon : IDisposable
{
    public required Action Show { get; init; }
    public required Action Pause { get; init; }
    public required Action Quit { get; init; }
    /// <summary>As the queue says it.</summary>
    public required Func<bool?> CanPause { get; init; }

    private bool _disposed;

    private TrayMenu BuildMenu()
    {
        var menu = new TrayMenu();
        menu.Add(T("Show downloads"), null, null, () => Show());
        if (CanPause() is { } pause)
            menu.Add(T(pause ? "Pause all" : "Resume all"), null, null, () => Pause());
        menu.AddSeparator();
        menu.Add(T("Quit"), null, null, () => Quit());
        return menu;
    }
}
