using System.ComponentModel;
using System.Text.RegularExpressions;
using System.Windows.Automation.Peers;
using System.Windows.Threading;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddDownloader.UI;

internal static partial class Parts
{
    [GeneratedRegex(@"[\d.,\s]+")]
    private static partial Regex Numbers();

    /// <summary>WPF does not say by itself that such a text has changed.</summary>
    static partial void Speak(TextBlock text)
    {
        var property = DependencyPropertyDescriptor.FromProperty(TextBlock.TextProperty, typeof(TextBlock));
        string last = "";
        void Say(object? sender, EventArgs e)
        {
            // Not each of the numbers that count up.
            var now = Numbers().Replace(text.Text, "");
            if (now == last) return;
            last = now;
            if (now.Length > 0)
                text.Dispatcher.BeginInvoke(DispatcherPriority.Background, () => UIElementAutomationPeer.CreatePeerForElement(text)?.RaiseAutomationEvent(AutomationEvents.LiveRegionChanged));
        }

        // The descriptor holds on to the text, so only while it is in a window.
        text.Loaded += (sender, e) => { property.RemoveValueChanged(text, Say); property.AddValueChanged(text, Say); Say(sender, e); };
        text.Unloaded += (_, _) => property.RemoveValueChanged(text, Say);
    }

    static partial void HideName(System.Windows.Window window, System.Windows.FrameworkElement layout)
    {
        layout.Margin = new System.Windows.Thickness(0, 28 - OddSnap.UI.OddSnapWindowChrome.TitleBarHeight, 0, 0);
        window.Loaded += (_, _) =>
        {
            if (window.Template.FindName("TitleText", window) is System.Windows.UIElement title) title.Visibility = System.Windows.Visibility.Hidden;
        };
    }
}
