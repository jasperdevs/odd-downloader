using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Documents;
using OddDownloader.Services;
using OddSnap.Helpers;
using OddSnap.UI;
using static OddDownloader.UI.Parts;

namespace OddDownloader.UI;

/// <summary>What is new, once after an update, in the corner. After OddSnap's WhatsNewWindow.</summary>
internal sealed class NewsWindow : WhatsNewWindow
{
    public NewsWindow(IReadOnlyList<NewsLine> news, Preferences settings)
    {
        Title = T("What's new in OddDownloader");
        Width = Sizes.DialogWidth;
        SizeToContent = SizeToContent.Height;
        ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false;
        ShowActivated = false;
        Topmost = true;
        WindowStartupLocation = WindowStartupLocation.Manual;
        FontFamily = UiChrome.UiFontFamily;
        OddSnapWindowChrome.Apply(this);
        SetResourceReference(ForegroundProperty, "TextFillColorPrimaryBrush");

        var logo = Logo(32);
        logo.Margin = new Thickness(0, 0, 12, 0);
        var title = new TextBlock { Text = Title, FontSize = Sizes.Subtitle, FontWeight = FontWeights.SemiBold, TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center };
        AutomationProperties.SetHeadingLevel(title, AutomationHeadingLevel.Level1);
        DockPanel.SetDock(logo, Dock.Left);
        var layout = new StackPanel { Children = { new DockPanel { Margin = new Thickness(0, 0, 0, 16), Children = { logo, title } } } };

        var list = new StackPanel { Margin = new Thickness(0, 0, 12, 0) };
        foreach (var line in news)
        {
            var text = new TextBlock { FontSize = Sizes.Text, TextWrapping = TextWrapping.Wrap };
            if (line.IsHeading)
            {
                text.Text = line.Text;
                text.FontWeight = FontWeights.SemiBold;
                text.Margin = new Thickness(0, list.Children.Count == 0 ? 0 : 8, 0, 8);
                AutomationProperties.SetHeadingLevel(text, AutomationHeadingLevel.Level2);
                list.Children.Add(text);
                continue;
            }

            if (line.Label.Length > 0)
                text.Inlines.Add(new Run(line.Label + " ") { FontWeight = FontWeights.SemiBold });
            text.Inlines.Add(new Run(line.Text));
            var dot = new TextBlock { Text = "•", FontSize = Sizes.Text, Width = 16 };
            DockPanel.SetDock(dot, Dock.Left);
            list.Children.Add(new DockPanel { Margin = new Thickness(0, 0, 0, 8), Children = { dot, text } });
        }

        layout.Children.Add(new ScrollViewer { MaxHeight = 260, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Content = list });
        var hide = WindowParts.Answer("Don't show again", () => { settings.Change(s => s.ShowNews = false); Close(); });
        var website = WindowParts.Answer("Website", () => { AppSystem.Open(Updates.Website); Close(); });
        var close = WindowParts.Answer("Close", Close, does: true, cancels: true);
        var answers = new WrapPanel { HorizontalAlignment = System.Windows.HorizontalAlignment.Right, Margin = new Thickness(0, 12, 0, 0) };
        foreach (var answer in WindowParts.InOrder(hide, website, close))
        {
            ((FrameworkElement)answer).Margin = new Thickness(8, 8, 0, 0);
            answers.Children.Add(answer);
        }

        layout.Children.Add(answers);
        var content = new Border { Padding = new Thickness(24, 20, 24, 20), Child = layout };
        Content = content;
        OddSnap.Services.LocalizationService.SetIsLeftToRight(list, true); // the notes are in English
        OddSnap.Services.LocalizationService.ApplyTo(this);
        UiScale.ApplyToWindow(this, content, scaleWindowBounds: true);
        SizeChanged += (_, _) => PutInCorner();
        Loaded += (_, _) => PutInCorner();
    }

    private void PutInCorner()
    {
        var area = WindowPlacement.WorkAreaOf(this);
        WindowPlacement.Put(this, area.Right - ActualWidth - 16, area.Bottom - ActualHeight - 16);
    }

    /// <summary>Whether to show it on this start. For someone new, nothing is new.</summary>
    internal static bool IsDue(Preferences settings, string version)
    {
        if (settings.LastNewsSeen == version)
            return false;
        if (!settings.IsNewHere && settings.ShowNews)
            return true;
        settings.Change(s => s.LastNewsSeen = version);
        return false;
    }
}
