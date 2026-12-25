using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;
using OddDownloader.Services;
using OddSnap.Helpers;
using OddSnap.Services;
using OddSnap.UI;
using static OddDownloader.UI.Parts;
using Image = System.Windows.Controls.Image;

namespace OddDownloader.UI;

/// <summary>
/// The first start, which is the same window in every app of the family: what the app is for, and what it can't find out
/// by itself. The main window opens when this one is closed.
/// </summary>
internal sealed class StartWindow : Window
{
    private const double Side = 32;

    public StartWindow(Downloader host)
    {
        Resources.MergedDictionaries.Add(new ResourceDictionary { Source = new Uri("pack://application:,,,/OddDownloader;component/UI/Styles.xaml") });
        Title = "OddDownloader"; // for the taskbar. The window itself doesn't show it
        (Width, Height) = (520, 560);
        ResizeMode = ResizeMode.NoResize;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;

        var logo = new Image { Source = AppLogo.Tile, Width = 56, Height = 56, HorizontalAlignment = System.Windows.HorizontalAlignment.Left };
        RenderOptions.SetBitmapScalingMode(logo, BitmapScalingMode.HighQuality);
        var title = Text(T("Welcome to OddDownloader"));
        (title.FontSize, title.FontWeight, title.Margin) = (Sizes.Title, FontWeights.SemiBold, new Thickness(0, 12, 0, 0));
        title.SetResourceReference(TextBlock.FontFamilyProperty, "UiDisplayFontFamily");
        AutomationProperties.SetHeadingLevel(title, AutomationHeadingLevel.Level1);
        var about = Quiet(T("Paste a link, and the video or its sound is in your folder. Only download what you have the right to."));
        about.Margin = new Thickness(0, 4, 0, 20);

        var where = Note(host.Settings.RealFolder);
        LocalizationService.SetIsLeftToRight(where, true);
        LocalizationService.SetSkipContentLocalization(where, true);
        var change = Do("Change", () =>
        {
            var dialog = new Microsoft.Win32.OpenFolderDialog { Title = T("Where to save downloads"), InitialDirectory = host.Settings.RealFolder };
            if (dialog.ShowDialog(this) != true) return;
            host.Settings.Change(s => s.Folder = dialog.FolderName);
            where.Text = host.Settings.RealFolder;
        });
        change.MinWidth = Sizes.AnswerWidth;
        var helpers = new HelperRow(host, stays: true);
        Closed += (_, _) => helpers.Close();

        var start = WindowParts.Answer("Start", Close, does: true);
        start.IsDefault = true;
        start.HorizontalAlignment = System.Windows.HorizontalAlignment.Right;
        var bottom = new Border { Margin = new Thickness(Side, 20, Side, 24), Child = start };
        DockPanel.SetDock(bottom, Dock.Bottom);
        var rows = new StackPanel { Children = { Setting(null, "Save to", "", change, below: where), helpers.View } };
        // What doesn't fit scrolls, and the button stays where it is.
        var layout = new DockPanel
        {
            Children =
            {
                bottom,
                new ScrollViewer
                {
                    VerticalScrollBarVisibility = ScrollBarVisibility.Auto, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled, Focusable = false,
                    Content = new StackPanel { Margin = new Thickness(Side, 0, Side, 0), Children = { logo, title, about, rows } },
                },
            },
        };
        Content = layout;
        FontFamily = UiChrome.UiFontFamily;
        Icon = AppLogo.Icon;
        SetResourceReference(BackgroundProperty, "SolidBackgroundFillColorBaseBrush");
        SetResourceReference(ForegroundProperty, "TextFillColorPrimaryBrush");
        LocalizationService.ApplyTo(this);
        WindowReveal.ShowWhenDrawn(this);
        UiScale.ApplyToWindow(this, layout, scaleWindowBounds: true);
        OddSnapWindowChrome.BlendTitleBar(this);
        HideTitle(this, layout);
        Loaded += (_, _) => start.Focus();
        PreviewKeyDown += (_, e) =>
        {
            if (e.Key != System.Windows.Input.Key.Escape) return;
            e.Handled = true;
            Close();
        };
    }

    /// <summary>A link came in between, and that comes first. This window opens again the next time.</summary>
    public bool IsPostponed { get; private set; }

    public void Postpone()
    {
        IsPostponed = true;
        Close();
    }
}
