using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using OddDownloader.Engine.Tools;
using OddDownloader.Services;
using OddSnap.Helpers;
using OddSnap.UI;
using static OddDownloader.UI.Parts;
using Button = Wpf.Ui.Controls.Button;
using ProgressBar = System.Windows.Controls.ProgressBar;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddDownloader.UI;

/// <summary>The first start: where files go, what they are, and the helpers.</summary>
internal sealed class SetupWindow : Window
{
    private readonly Downloader _host;
    private readonly CancellationTokenSource _stop = new();
    private readonly TextBlock _state = new() { FontSize = Sizes.SmallText, TextWrapping = TextWrapping.Wrap };
    private readonly ProgressBar _bar = new() { Margin = new Thickness(0, 8, 0, 0), Maximum = 1, Visibility = Visibility.Collapsed };
    private readonly Button _go;

    public SetupWindow(Downloader host)
    {
        _host = host;
        Title = "OddDownloader";
        Width = 520;
        SizeToContent = SizeToContent.Height;
        ResizeMode = ResizeMode.NoResize;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        FontFamily = UiChrome.UiFontFamily;
        Icon = AppLogo.Icon;
        SetResourceReference(BackgroundProperty, "SolidBackgroundFillColorBaseBrush");
        SetResourceReference(ForegroundProperty, "TextFillColorPrimaryBrush");

        var page = new StackPanel { Margin = new Thickness(24, 12, 24, 0) };
        var logo = new System.Windows.Controls.Image { Source = AppLogo.Tile, Width = 56, Height = 56 };
        logo.HorizontalAlignment = System.Windows.HorizontalAlignment.Left;
        logo.Margin = new Thickness(0, 0, 0, 12);
        page.Children.Add(logo);
        var title = new TextBlock { Text = T("Welcome to OddDownloader"), FontSize = Sizes.Title, FontWeight = FontWeights.SemiBold, TextWrapping = TextWrapping.Wrap };
        title.SetResourceReference(TextBlock.FontFamilyProperty, "UiDisplayFontFamily");
        AutomationProperties.SetHeadingLevel(title, AutomationHeadingLevel.Level1);
        page.Children.Add(title);
        page.Children.Add(Quiet("Paste a link, choose what you want, and get a file that plays everywhere.", new Thickness(0, 4, 0, 20), Sizes.Text));

        var settings = host.Settings;
        var where = new TextBlock { Text = settings.RealFolder, FontSize = Sizes.SmallText, TextTrimming = TextTrimming.CharacterEllipsis };
        where.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        page.Children.Add(Row("Save to", where, Do("Change", () =>
        {
            var dialog = new Microsoft.Win32.OpenFolderDialog { Title = T("Where to save downloads"), InitialDirectory = settings.RealFolder };
            if (dialog.ShowDialog(this) != true)
                return;
            settings.Change(s => s.Folder = dialog.FolderName);
            where.Text = settings.RealFolder;
        })));
        page.Children.Add(Row("Start with", null, Choice(settings.AudioOnly, audio => settings.Change(s => s.AudioOnly = audio), (T("Video"), false), (T("Only the sound"), true))));

        _state.Text = T("OddDownloader needs three free helpers: yt-dlp, FFmpeg, and Deno. They are up to 170 MB to download, and come from their makers.");
        _state.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        Announce(_state);
        page.Children.Add(new StackPanel { Margin = new Thickness(0, 16, 0, 0), MinHeight = 64, Children = { _state, _bar } });
        page.Children.Add(Quiet("Only download what you have the right to.", new Thickness(0, 4, 0, 0), Sizes.SmallText));

        var later = WindowParts.Answer("Later", Finish, cancels: true, tip: T("They come with the first download then"));
        _go = WindowParts.Answer("Get them", () => _ = GetAsync(), does: true);
        _go.IsDefault = true;
        var footer = WindowParts.Footer(null, later, _go);
        var all = new StackPanel { Children = { page, footer } };
        Content = all;
        OddSnap.Services.LocalizationService.ApplyTo(this);
        UiScale.ApplyToWindow(this, all, scaleWindowBounds: true);
        OddSnapWindowChrome.BlendTitleBar(this);
        Closed += (_, _) => _stop.Cancel();
    }

    /// <summary>Set up, and not just closed.</summary>
    public event Action? Finished;

    private static TextBlock Quiet(string text, Thickness margin, double size)
    {
        var line = new TextBlock { Text = T(text), FontSize = size, TextWrapping = TextWrapping.Wrap, Margin = margin };
        line.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        return line;
    }

    private static Border Row(string title, UIElement? below, FrameworkElement control)
    {
        var words = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 16, 0) };
        words.Children.Add(new TextBlock { Text = T(title), FontSize = Sizes.Text });
        if (below is not null)
            words.Children.Add(below);
        AutomationProperties.SetName(control, T(title));
        var line = new DockPanel();
        DockPanel.SetDock(control, Dock.Right);
        line.Children.Add(control);
        line.Children.Add(words);
        var card = new Border { Child = line, Padding = new Thickness(16, 8, 16, 8), MinHeight = 56, Margin = new Thickness(0, 0, 0, 4), BorderThickness = new Thickness(1) };
        card.SetResourceReference(Border.BackgroundProperty, "CardBackgroundFillColorDefaultBrush");
        card.SetResourceReference(Border.BorderBrushProperty, "CardStrokeColorDefaultBrush");
        card.SetResourceReference(Border.CornerRadiusProperty, "ControlCornerRadius");
        return card;
    }

    private async Task GetAsync()
    {
        _go.IsEnabled = false;
        _bar.Visibility = Visibility.Visible;
        try
        {
            foreach (var tool in Enum.GetValues<Tool>())
            {
                long shown = 0;
                await _host.Tools.NeedAsync(tool, p =>
                {
                    // It reports far more often than anyone can read.
                    if (!p.Unpacking && Environment.TickCount64 - Interlocked.Read(ref shown) < 100)
                        return;
                    Interlocked.Exchange(ref shown, Environment.TickCount64);
                    Dispatcher.BeginInvoke(() =>
                    {
                        _state.Text = p.Unpacking ? T("Unpacking {0}", Downloader.Name(tool)) : p.Total is { } total ? T("Getting {0}, {1} of {2}", Downloader.Name(tool), Words.Size(p.Bytes), Words.Size(total)) : T("Getting {0}", Downloader.Name(tool));
                        _bar.IsIndeterminate = p.Unpacking || p.Total is not > 0;
                        _bar.Value = p.Total is > 0 and var all ? (double)p.Bytes / all : 0;
                    });
                }, _stop.Token);
            }

            Finish();
        }
        catch (OperationCanceledException) { }
        catch (Exception e) when (e is ToolException or System.Net.Http.HttpRequestException or System.IO.IOException or UnauthorizedAccessException)
        {
            Log.Write("WARN", "setup", "A helper could not be had.", e);
            _bar.Visibility = Visibility.Collapsed;
            _state.Text = T("This did not work. Check your connection and that there is enough space, then try again.");
            _go.Content = T("Try again");
            _go.IsEnabled = true;
        }
    }

    private void Finish()
    {
        _host.Settings.Change(s => s.IsSetUp = true);
        Finished?.Invoke();
        Close();
    }
}
