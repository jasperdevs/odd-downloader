using System.Windows;
using System.Windows.Controls;
using OddDownloader.Services;
using OddSnap.Toolkit;
using OddSnap.UI;
using RadioButton = System.Windows.Controls.RadioButton;

namespace OddDownloader.UI;

/// <summary>The menu as each system has it. After OddSnap's SettingsWindow.Desktop.cs.</summary>
public partial class MainWindow : IWindowMenuOwner
{
    private readonly List<int> _visited = [];
    private int _visit = -1;
    private bool? _isRightToLeft;

    private List<RadioButton> MenuPages => [.. NavItems.Children.OfType<RadioButton>()];

    partial void MenuChanged()
    {
        if (Look.SystemMenuWidth == 0 || !IsLoaded || new System.Windows.Interop.WindowInteropHelper(this).Handle is not (not 0 and var window))
            return;
        var pages = MenuPages;
        int open = pages.IndexOf(_currentTab);
        if (_visit < 0 || _visited[_visit] != open)
        {
            _visited.RemoveRange(_visit + 1, _visited.Count - _visit - 1);
            _visited.Add(open);
            _visit++;
        }

        var items = new List<WindowMenuItem>();
        bool newGroup = false;
        foreach (UIElement child in NavItems.Children)
        {
            if (child is RadioButton page)
                items.Add(new WindowMenuItem((string)page.Tag, page.Content as string ?? "", newGroup));
            newGroup = child is not RadioButton;
        }

        OddSnap.Toolkit.Desktop.Current.SetMenu(window, new WindowMenu(this, items)
        {
            Chosen = open, Title = PageTitleText.Text, AppName = "OddDownloader", AppVersion = SidebarVersionText.Text, AppPicture = Png(AppLogo.Picture),
            Search = SearchBox.Text, SearchHint = SearchBox.PlaceholderText, CanGoBack = _visit > 0, CanGoForward = _visit < _visited.Count - 1, IsDark = Theme.IsDark,
        });
    }

    private static (object Picture, byte[] Png)? _logo;

    private static byte[] Png(System.Windows.Media.Imaging.BitmapSource picture)
    {
        if (_logo is { } last && ReferenceEquals(last.Picture, picture))
            return last.Png;
        var encoder = new System.Windows.Media.Imaging.PngBitmapEncoder();
        encoder.Frames.Add(System.Windows.Media.Imaging.BitmapFrame.Create(picture));
        using var png = new System.IO.MemoryStream();
        encoder.Save(png);
        _logo = (picture, png.ToArray());
        return _logo.Value.Png;
    }

    void IWindowMenuOwner.Open(int item) => MenuPages[item].IsChecked = true;

    void IWindowMenuOwner.Go(bool back)
    {
        int visit = _visit + (back ? -1 : 1);
        if (visit < 0 || visit >= _visited.Count)
            return;
        _visit = visit;
        MenuPages[_visited[visit]].IsChecked = true;
    }

    void IWindowMenuOwner.Search(string text) => SearchBox.Text = text;

    bool IWindowMenuOwner.SearchKey(MenuKey key)
    {
        if (key == MenuKey.Escape) return false; // the box empties itself
        FocusFirst();
        return true;
    }

    private void MakeRoomForSystemMenu()
    {
        double scale = UiScale.Current;
        MinWidth = Look.SystemMenuWidth + 484 * scale;
        SidebarPane.Width = Look.SystemMenuWidth / scale;
        Grid.SetRow(SidebarPane, 0);
        Grid.SetRowSpan(SidebarPane, 2);
        // The toolbar has the same height at every scale. The page begins 8 below it, and 48 of that is its own.
        ((Grid)TitleStrip.Parent!).RowDefinitions[0].Height = new GridLength(Math.Max(0, 60 / scale - 48));
        TitleText.Visibility = PageTitleText.Visibility = Visibility.Collapsed;
    }

    partial void PutSidebarOnGlass(bool narrow)
    {
        var system = OddSnap.Toolkit.Desktop.Current;
        if (system.IsRightToLeft is { } rightToLeft && rightToLeft != _isRightToLeft)
            OddSnap.Services.LocalizationService.KeepSides((Grid)SidebarPane.Parent!, (_isRightToLeft = rightToLeft).Value);
        if (Look.SystemMenuWidth > 0)
        {
            MakeRoomForSystemMenu();
            return;
        }

        var glass = system.Glass;
        if (SystemLook.IsMac && glass == GlassKind.None)
            return;
        bool panel = glass == GlassKind.Liquid && !OperatingSystem.IsMacOSVersionAtLeast(27);
        SidebarPane.SetResourceReference(Border.BackgroundProperty, "SidebarBackgroundBrush");
        SidebarPane.CornerRadius = new CornerRadius(panel ? 18 : 0);
        SidebarPane.Margin = new Thickness(panel ? 8 : 0);
        Grid.SetRow(SidebarPane, narrow ? 1 : 0);
        Grid.SetRowSpan(SidebarPane, narrow ? 1 : 2);
        SidebarPane.Padding = new Thickness(10, narrow || !SystemLook.IsMac ? 10 : panel ? 46 : glass == GlassKind.Liquid ? 52 : 40, 10, 0);
        // There the search is the first thing, under the buttons of the window.
        if (SystemLook.IsMac)
        {
            (SearchBox.Height, SearchBox.Margin) = (28, new Thickness(0, 0, 0, 14));
            Grid.SetRow(SearchBox, 0);
            Grid.SetRow(SidebarName, 1);
        }
        ((Grid)TitleStrip.Parent!).RowDefinitions[0].Height = new GridLength(narrow ? OddSnapWindowChrome.TitleBarHeight : 14);
        System.Windows.Controls.Panel.SetZIndex(TitleStrip, 22);
        TitleText.Visibility = narrow ? Visibility.Visible : Visibility.Collapsed;
    }
}
