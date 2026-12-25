using System.Windows;
using System.Windows.Controls;
using OddSnap.UI;

namespace OddDownloader.UI;

public partial class MainWindow
{
    private const double ScrollBarWidth = 14;

    partial void PrepareWindow() => WindowReveal.ShowWhenDrawn(this);

    /// <summary>It takes its place from the margin, so that nothing moves when it comes.</summary>
    static partial void MakeRoomForScrollBar(ScrollViewer page) => page.ScrollChanged += (sender, e) =>
    {
        if (e.OriginalSource != sender) return;
        var right = page.ScrollableHeight > 0 ? 24 - ScrollBarWidth : 24;
        if (page.Padding.Right != right) page.Padding = new Thickness(24, 48, right, 0);
    };
}
