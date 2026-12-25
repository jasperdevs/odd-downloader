using System.Windows;
using System.Windows.Controls;
using OddDownloader.Services;
using static OddDownloader.UI.Parts;
using Button = Wpf.Ui.Controls.Button;
using ProgressBar = System.Windows.Controls.ProgressBar;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddDownloader.UI;

/// <summary>The helpers as one row: what they are for and how large, how far they are, or what went wrong. In the first start and on the page for downloads.</summary>
internal sealed class HelperRow
{
    private readonly Downloader _host;
    private readonly TextBlock _about = Note("");
    private readonly ProgressBar _bar = new() { Maximum = 1, Margin = new Thickness(0, 8, 0, 4) };
    private readonly Button _button;
    private readonly System.Windows.Threading.DispatcherTimer _tick = new() { Interval = TimeSpan.FromMilliseconds(250) };
    private readonly bool _stays;
    private bool _isOver;

    /// <param name="stays">It is there from beginning to end. Otherwise only while there is something to do or to see.</param>
    public HelperRow(Downloader host, bool stays)
    {
        (_host, _stays) = (host, stays);
        Announce(_about);
        _button = Do("Download", Clicked);
        _button.MinWidth = Sizes.AnswerWidth;
        View = Setting(null, "Helpers", "", _button, below: new StackPanel { Children = { _about, _bar } });
        _tick.Tick += (_, _) => Show();
        host.Helpers.Changed += Changed;
        Show();
    }

    public Border View { get; }

    public void Close()
    {
        _isOver = true;
        _tick.Stop();
        _host.Helpers.Changed -= Changed;
    }

    private void Clicked()
    {
        if (_host.Helpers.IsGetting) _host.Helpers.Cancel();
        else _host.Helpers.Get();
        Show();
    }

    private void Changed() => View.Dispatcher.BeginInvoke(Show);

    private void Show()
    {
        if (_isOver) return;
        var helpers = _host.Helpers;
        var (getting, progress, here) = (helpers.IsGetting, helpers.Progress, helpers.AreHere);
        var busy = getting || progress is not null;
        View.Visibility = _stays || busy || !here || helpers.IsAsking ? Visibility.Visible : Visibility.Collapsed;
        var about = progress is { } now
            ? now.Unpacking ? T("Unpacking {0}", Downloader.Name(now.Tool))
                : now.Total is > 0 and var total ? T("Getting {0}, {1} of {2}. This is only needed once.", Downloader.Name(now.Tool), Words.Size(now.Bytes), Words.Size(total))
                : T("Getting {0}. This is only needed once.", Downloader.Name(now.Tool))
            : getting ? T("Starting")
            : helpers.DidNotWork ? T("This did not work. Check your connection and that there is enough space, then try again.")
            : here && !helpers.IsAsking ? T("They are here.")
            : T(helpers.IsAsking ? "Your link waits for them. They are yt-dlp, FFmpeg, and Deno, free from their makers, and up to 170 MB."
                : "They find, get, and join the videos: yt-dlp, FFmpeg, and Deno, free from their makers. Up to 170 MB.");
        // The same words again would be read out again.
        if (_about.Text != about) _about.Text = about;
        _bar.Visibility = busy ? Visibility.Visible : Visibility.Collapsed;
        _bar.IsIndeterminate = busy && progress is not { Unpacking: false, Total: > 0 };
        _bar.Value = progress is { Total: > 0 and var all, Bytes: var bytes } ? (double)bytes / all : 0;
        _button.Visibility = getting || !busy && (!here || helpers.IsAsking) ? Visibility.Visible : Visibility.Collapsed;
        var does = T(getting ? "Cancel" : helpers.DidNotWork ? "Try again" : "Download");
        if (_button.Content as string != does)
        {
            _button.Content = does;
            System.Windows.Automation.AutomationProperties.SetName(_button, does + ", " + T("Helpers"));
        }
        // One thing on the page can be the main one, and with a link that waits it is this.
        _button.Appearance = helpers.IsAsking && !_stays ? Wpf.Ui.Controls.ControlAppearance.Primary : Wpf.Ui.Controls.ControlAppearance.Secondary;
        if (busy) _tick.Start(); else _tick.Stop();
    }
}
