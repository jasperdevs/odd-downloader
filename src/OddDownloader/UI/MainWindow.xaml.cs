using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using OddDownloader.Services;
using OddSnap.Services;
using OddSnap.UI;
using static OddDownloader.UI.Parts;
using RadioButton = System.Windows.Controls.RadioButton;

namespace OddDownloader.UI;

/// <summary>The window: the downloads, and the settings beside them. Its frame is that of OddSnap's settings.</summary>
public partial class MainWindow : Window
{
    // As in OddSnap: when narrow the menu opens over the page, and cards stop growing at 1000.
    private const double NarrowBelowWidth = 760, MaxPageWidth = 1000, PageBottomSpace = 24;

    private readonly Downloader _host;
    private readonly Dictionary<RadioButton, ScrollViewer> _pages = [];
    private bool? _narrow;
    private bool _small;
    private bool _menuOpen, _isClosed;
    private RadioButton _currentTab;
    private int _shownIndex;

    public MainWindow(Downloader host)
    {
        _host = host;
        InitializeComponent();
        _currentTab = DownloadsTab;
        SidebarVersionText.Text = "v" + Updates.Version;
        PrepareWindow();
        OddSnapWindowChrome.ExtendIntoTitleBar(this);
        ApplyLook();
        Theme.Changed += ApplyLook;
        UiScale.Changed += ScaleChanged;
        _ = new OddSnap.UI.Controls.SlidingIndicator(NavIndicator, NavItems, System.Windows.Controls.Orientation.Vertical);
        ApplySidebarMode(narrow: false);
        ShowPage(DownloadsTab, animate: false);
        SizeChanged += (_, _) => UpdateLayoutForWidth();
        PageHost.SizeChanged += (_, _) => UpdateLayoutForWidth();
        Loaded += (_, _) =>
        {
            LocalizationService.ApplyTo(this);
            MenuChanged();
            _paste?.Focus();
            ListenToClipboard();
            Dispatcher.BeginInvoke(System.Windows.Threading.DispatcherPriority.ApplicationIdle, PrepareNextPage);
        };
        Activated += (_, _) =>
        {
            DoneToast.CloseAll();
            // Who comes to this window mostly has a link to paste.
            Dispatcher.BeginInvoke(System.Windows.Threading.DispatcherPriority.ApplicationIdle, () => _ = _host.Fetcher.GetReadyAsync());
        };
        KeyDown += OnKeyDown;
        HookQueue();
        Closed += (_, _) =>
        {
            _isClosed = true;
            Theme.Changed -= ApplyLook;
            UiScale.Changed -= ScaleChanged;
            UnhookQueue();
        };
    }

    /// <summary>What only one system needs: on Windows, a window that is shown when it is drawn.</summary>
    partial void PrepareWindow();

    /// <summary>The menu, where the system shows it by itself: on a Mac.</summary>
    partial void MenuChanged();

    partial void PutSidebarOnGlass(bool narrow);

    /// <summary>What is in the window grows, and the window stays as large as somebody made it. It only grows when it would be too small.</summary>
    private void ScaleChanged(double scale)
    {
        var (width, height, left, top, isNormal) = (ActualWidth, ActualHeight, Left, Top, WindowState == WindowState.Normal);
        ApplyLook();
        if (!isNormal || width <= 0 || height <= 0) return;
        (Width, Height) = (Math.Max(width, MinWidth), Math.Max(height, MinHeight));
        if (width >= MinWidth && height >= MinHeight) (Left, Top) = (left, top);
    }

    private void ApplyLook()
    {
        Theme.ApplyTo(Application.Current.Resources);
        OuterBorder.SetResourceReference(Border.BackgroundProperty, "ThemeWindowBackgroundBrush");
        SetResourceReference(ForegroundProperty, "ThemeTextPrimaryBrush");
        Icon = AppLogo.Icon;
        SidebarLogo.Source = AppLogo.Picture;
        if (_aboutLogo is not null)
            _aboutLogo.Source = AppLogo.Picture;
        UiScale.ApplyToWindow(this, OuterBorder, scaleWindowBounds: true);
        if (_narrow is { } narrow)
            PutSidebarOnGlass(narrow);
        MenuChanged();
    }

    // ── Pages ────────────────────────────────────────────────────

    // Checked, not Click, so that the keyboard and screen readers switch pages too.
    private void TabChanged(object sender, RoutedEventArgs e)
    {
        if (IsLoaded && sender is RadioButton tab)
            ShowPage(tab, animate: true);
    }

    private void ShowPage(RadioButton tab, bool animate)
    {
        SetMenuOpen(false);
        var page = PageOf(tab);
        foreach (var other in _pages.Values)
            other.Visibility = ReferenceEquals(other, page) ? Visibility.Visible : Visibility.Collapsed;
        PageTitleText.Text = tab.Content as string ?? "";
        int index = NavItems.Children.IndexOf(tab);
        if (animate && !ReferenceEquals(tab, _currentTab))
            PageTransition.EnterPage(page, forward: index > _shownIndex);
        (_currentTab, _shownIndex) = (tab, index);
        FitPagesToWidth();
        MenuChanged();
        if (!SettingsTabs.Contains(tab)) return;
        ShowHelpers();
        if (!_lookingForNew) ShowFollowed();
    }

    /// <summary>On Windows the scroll bar stands beside the page. Elsewhere it lies over it.</summary>
    static partial void MakeRoomForScrollBar(ScrollViewer page);

    private ScrollViewer PageOf(RadioButton tab)
    {
        if (_pages.TryGetValue(tab, out var page)) return page;
        _pages[tab] = page = new ScrollViewer
        {
            Content = Build(tab), VerticalScrollBarVisibility = ScrollBarVisibility.Auto, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
            Padding = new Thickness(24, 48, 24, 0),
        };
        MakeRoomForScrollBar(page);
        PageHost.Children.Add(page);
        LocalizationService.ApplyTo(page);
        // That puts back the texts from when the page was made, once it is there.
        if (tab == DownloadsTab) page.Loaded += (_, _) => ShowFolder();
        return page;
    }

    /// <summary>
    /// The first visit to a page takes ten times as long as the next ones, because everything on it is made then. So that
    /// is done one page at a time while nobody clicks or types: laid out once where it can't be seen, and put away.
    /// </summary>
    private void PrepareNextPage()
    {
        if (_isClosed || NavItems.Children.OfType<RadioButton>().FirstOrDefault(tab => !_pages.ContainsKey(tab)) is not { } next) return;
        var page = PageOf(next);
        page.Visibility = Visibility.Hidden;
        FitPagesToWidth();
        Dispatcher.BeginInvoke(System.Windows.Threading.DispatcherPriority.ApplicationIdle, () =>
        {
            if (_currentTab != next) page.Visibility = Visibility.Collapsed;
            PrepareNextPage();
        });
    }

    private StackPanel Build(RadioButton tab) =>
        tab == DownloadsTab ? BuildDownloads() : tab == GeneralTab ? BuildGeneral() : tab == DownloadingTab ? BuildDownloading() : tab == FilesTab ? BuildFiles() : tab == SitesTab ? BuildSites() : BuildAbout();

    /// <param name="page">Downloads, About, or one of the groups of the settings. "Settings" is the first of those.</param>
    internal void Open(string page)
    {
        var tab = NavItems.Children.OfType<RadioButton>().FirstOrDefault(item => item.Name == page + "Tab") ?? GeneralTab;
        if (tab.IsChecked != true)
            tab.IsChecked = true;
        if (!IsLoaded)
            ShowPage(tab, animate: false);
    }

    /// <summary>The page under this name was changed from elsewhere, so it is built again when it is opened.</summary>
    private void Forget(RadioButton tab)
    {
        double at = 0;
        if (_pages.Remove(tab, out var page))
        {
            at = page.VerticalOffset;
            PageHost.Children.Remove(page);
        }
        if (_currentTab != tab) return;
        ShowPage(tab, animate: false);
        PageOf(tab).UpdateLayout();
        PageOf(tab).ScrollToVerticalOffset(at);
    }

    /// <summary>The settings were changed on the command line.</summary>
    internal void SettingsChanged()
    {
        ListenToClipboard();
        foreach (var tab in (RadioButton[])[.. SettingsTabs, AboutTab])
            Forget(tab);
    }

    // ── Width and menu ───────────────────────────────────────────

    private void UpdateLayoutForWidth()
    {
        // On a Mac and Linux the system's own look has the menu, and the window can be small all the same.
        bool small = ActualWidth < NarrowBelowWidth * UiScale.Current, narrow = small && Look.SystemMenuWidth == 0;
        if (_small != small)
        {
            _small = small;
            if (_folder is not null) ShowFolder();
        }
        if (_narrow != narrow)
            ApplySidebarMode(narrow);
        FitPagesToWidth();
    }

    private void FitPagesToWidth()
    {
        if (PageHost.ActualWidth <= 0)
            return;
        foreach (var page in _pages.Values)
            if (page.Content is FrameworkElement content)
                content.Margin = new Thickness(0, 0, Math.Max(0, PageHost.ActualWidth - 48 - MaxPageWidth), PageBottomSpace);
    }

    private void ApplySidebarMode(bool narrow)
    {
        _narrow = narrow;
        ShowFoundHead();
        Grid.SetColumnSpan(SidebarPane, narrow ? 2 : 1);
        if (narrow)
            SidebarPane.SetResourceReference(Border.BackgroundProperty, "SolidBackgroundFillColorQuarternaryBrush");
        else
            SidebarPane.Background = null;
        PutSidebarOnGlass(narrow);
        // In a wide window the name is in the menu already.
        TitleText.Visibility = narrow ? Visibility.Visible : Visibility.Collapsed;
        MenuButton.Visibility = narrow ? Visibility.Visible : Visibility.Collapsed;
        SetMenuOpen(false);
    }

    private void SetMenuOpen(bool open)
    {
        bool slide = open && !_menuOpen && !Motion.Disabled;
        _menuOpen = open;
        // The menu of the system is above the room of ours.
        SidebarPane.Visibility = Look.SystemMenuWidth > 0 ? Visibility.Hidden : open || _narrow == false ? Visibility.Visible : Visibility.Collapsed;
        MenuDismissArea.Visibility = open ? Visibility.Visible : Visibility.Collapsed;
        SidebarOffset.BeginAnimation(System.Windows.Media.TranslateTransform.XProperty, slide ? Motion.FromTo(-SidebarPane.Width, 0, 200, Motion.SmoothOut) : null);
    }

    // ── Search ───────────────────────────────────────────────────

    private void SearchBox_TextChanged(object sender, TextChangedEventArgs e)
    {
        if (_choices is null) return;
        TakeBack(_clear!);
        if (SearchBox.Text.Length > 0 && _currentTab != DownloadsTab)
        {
            var open = _menuOpen;
            Open("Downloads");
            if (open) SetMenuOpen(true);
            SearchBox.Focus();
        }
        Sync();
        ToTop();
        MenuChanged();
    }

    private void SearchBox_PreviewKeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (e.Key == Key.Escape && SearchBox.Text.Length > 0) SearchBox.Text = "";
        // In a narrow window the menu lies over what was found.
        else if (e.Key is Key.Enter or Key.Down) { SetMenuOpen(false); FocusFirst(); }
        else return;
        e.Handled = true;
    }

    private void MenuButton_Click(object sender, RoutedEventArgs e)
    {
        SetMenuOpen(!_menuOpen);
        if (_menuOpen)
            _currentTab.Focus();
    }

    private void MenuDismissArea_MouseLeftButtonDown(object sender, MouseButtonEventArgs e) => SetMenuOpen(false);

    private void OnKeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (e.Key == Key.Escape && _menuOpen)
        {
            SetMenuOpen(false);
            e.Handled = true;
        }
        // The box for links takes care of itself when it has the keyboard.
        else if (e.Key == Key.V && (Keyboard.Modifiers & (ModifierKeys.Control | ModifierKeys.Windows)) != 0 && _currentTab == DownloadsTab && e.OriginalSource is not System.Windows.Controls.TextBox)
        {
            Paste();
            e.Handled = true;
        }
    }

    /// <summary>In front of everything, also when it was hidden.</summary>
    public void ComeToFront()
    {
        Show();
        if (WindowState == WindowState.Minimized)
            WindowState = WindowState.Normal;
        Activate();
    }
}
