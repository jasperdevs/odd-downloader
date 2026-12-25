using System.Windows;
using System.Windows.Shell;
using OddSnap.UI;

namespace OddDownloader.UI;

internal static partial class Parts
{
    /// <summary>The buttons of the window are over its content, and the logo starts below them.</summary>
    static partial void HideName(Window window, FrameworkElement layout)
    {
        double bar = SystemLook.IsMac ? 32 : 46;
        window.ExtendsIntoTitleBar = true;
        window.TitleBarHeight = bar;
        WindowChrome.SetWindowChrome(window, new WindowChrome { CaptionHeight = bar });
        layout.Margin = new Thickness(0, SystemLook.IsMac ? 44 : 52, 0, 0);
    }
}
