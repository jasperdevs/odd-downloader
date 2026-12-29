using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media.Imaging;
using OddSnap.Services;
using Wpf.Ui.Controls;
using Button = Wpf.Ui.Controls.Button;
using MenuItem = System.Windows.Controls.MenuItem;
using Image = System.Windows.Controls.Image;
using Orientation = System.Windows.Controls.Orientation;
using RadioButton = System.Windows.Controls.RadioButton;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddDownloader.UI;

/// <summary>What the pages are put together from. The styles are those of MainWindow.xaml, by name.</summary>
internal static partial class Parts
{
    public const string Icons = "Segoe Fluent Icons, Segoe MDL2 Assets";

    public static string T(string text) => LocalizationService.Translate(text);
    public static string T(string text, params object?[] with) => LocalizationService.Format(text, with);

    /// <summary>Read out by a screen reader when it appears or changes.</summary>
    public static void Announce(TextBlock text, AutomationLiveSetting how = AutomationLiveSetting.Polite)
    {
        AutomationProperties.SetLiveSetting(text, how);
        Speak(text);
    }

    /// <summary>What Windows needs for it. The toolkit does it by itself.</summary>
    static partial void Speak(TextBlock text);

    public static T1 Styled<T1>(this T1 element, string style) where T1 : FrameworkElement
    {
        element.SetResourceReference(FrameworkElement.StyleProperty, style);
        return element;
    }

    public static TextBlock Text(string text, string style = "SettingTitle") => new TextBlock { Text = text }.Styled(style);

    /// <summary>Small and quiet: descriptions and notes.</summary>
    public static TextBlock Note(string text) => Text(text, "SettingDescription");

    public static TextBlock Heading(string text, bool first = false)
    {
        var heading = Text(T(text), "SectionLabel");
        if (!first)
            heading.Margin = new Thickness(0, 20, 0, 8);
        AutomationProperties.SetHeadingLevel(heading, AutomationHeadingLevel.Level2);
        return heading;
    }

    public static Border Card(UIElement child) => new Border { Child = child }.Styled("SettingCard");

    public static Button Icon(string glyph, string name, Action clicked)
    {
        var button = new Button { Content = glyph, ToolTip = name }.Styled("IconAction");
        LocalizationService.SetSkipContentLocalization(button, true);
        AutomationProperties.SetName(button, name);
        button.Click += (_, _) => clicked();
        return button;
    }

    /// <summary>With one of the icons that Windows' own font does not have in this shape.</summary>
    public static Button Icon(SymbolRegular symbol, string name, Action clicked)
    {
        var button = Icon("", name, clicked);
        button.Content = new SymbolIcon(symbol, Sizes.PictureIcon);
        return button;
    }

    public static Button Do(string text, Action clicked, bool main = false)
    {
        var button = new Button
        {
            Content = T(text), Height = Sizes.ControlHeight, FontSize = Sizes.Text, MinWidth = main ? Sizes.AnswerWidth : 0,
            Appearance = main ? ControlAppearance.Primary : ControlAppearance.Secondary, VerticalAlignment = VerticalAlignment.Center,
        };
        button.Click += (_, _) => clicked();
        return button;
    }

    /// <summary>As large as the main text, and quiet.</summary>
    public static TextBlock Quiet(string text)
    {
        var quiet = Text(text);
        quiet.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        return quiet;
    }

    /// <summary>For the first start: no name in the bar at the top, and what is in the window begins beside its button.</summary>
    static partial void HideName(Window window, FrameworkElement layout);
    public static void HideTitle(Window window, FrameworkElement layout) => HideName(window, layout);

    /// <summary>One setting: an icon, its name, what it does, and the control for it.</summary>
    /// <param name="glyph">Null in the first start and beside the downloads, where rows have no icon.</param>
    public static Border Setting(string? glyph, string title, string about, FrameworkElement? control, UIElement? below = null)
    {
        var row = new Grid().Styled("SettingRow");
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        if (glyph is not null)
            row.Children.Add(new Border { Child = Text(glyph, "SettingIconGlyph") }.Styled("SettingIconFrame"));
        var words = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 16, 0) };
        words.Children.Add(Text(T(title)));
        if (about.Length > 0)
            words.Children.Add(Note(T(about)));
        if (below is not null)
            words.Children.Add(below);
        Grid.SetColumn(words, 1);
        row.Children.Add(words);
        if (control is not null)
        {
            control.VerticalAlignment = VerticalAlignment.Center;
            // A button says what it does, and what for.
            if (AutomationProperties.GetName(control).Length == 0)
                AutomationProperties.SetName(control, control is Button { Content: string does } ? does + ", " + T(title) : T(title));
            if (about.Length > 0)
                AutomationProperties.SetHelpText(control, T(about));
            Grid.SetColumn(control, 2);
            row.Children.Add(control);
        }

        return Card(row);
    }

    /// <summary>A row with others behind it, which most people never need. They come below it with a click.</summary>
    public static StackPanel Fold(string glyph, string title, string about, params UIElement[] inside)
    {
        var body = new StackPanel { Visibility = Visibility.Collapsed, Margin = new Thickness(24, 0, 0, 0) };
        foreach (var one in inside) body.Children.Add(one);
        Button? arrow = null;
        void Turn()
        {
            var open = body.Visibility != Visibility.Visible;
            body.Visibility = open ? Visibility.Visible : Visibility.Collapsed;
            // The same arrow turned around: Linux and the Mac have none that points up.
            arrow!.RenderTransform = new System.Windows.Media.RotateTransform(open ? 180 : 0);
            AutomationProperties.SetHelpText(arrow, T(open ? "Open" : "Closed"));
        }
        arrow = Icon("\uE70D", T(title), Turn);
        arrow.RenderTransformOrigin = new System.Windows.Point(0.5, 0.5);
        var row = Setting(glyph, title, about, arrow);
        AutomationProperties.SetHelpText(arrow, T("Closed"));
        row.Cursor = System.Windows.Input.Cursors.Hand;
        // The button keeps its own clicks to itself.
        row.MouseLeftButtonUp += (_, _) => Turn();
        var both = new StackPanel { Children = { row, body } };
        // Linux and the Mac join cards that touch, and these are boxes of their own.
        if (System.Windows.Application.Current?.TryFindResource("#HistoryTabIndicator") is not null)
            (body.Margin, both.Margin) = (new Thickness(24, 8, 0, 0), new Thickness(0, 0, 0, 8));
        return both;
    }

    /// <summary>For what can't be taken back: the first click asks, and a second one within a few seconds does it.</summary>
    /// <remarks>What is asked about can change in between. Then <see cref="TakeBack"/> takes the question away.</remarks>
    public static Button DoTwice(string text, Func<string> ask, Action clicked)
    {
        Button? button = null;
        var over = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromSeconds(6) };
        var asked = 0L;
        void Rest() { over.Stop(); button!.Content = T(text); }
        button = Do(text, () =>
        {
            // The second half of a double click is no answer, and neither is one to another question than the one on the button.
            if (over.IsEnabled && Environment.TickCount64 - asked < DoubleClick) return;
            if (over.IsEnabled && button!.Content as string == ask()) { Rest(); clicked(); return; }
            over.Stop();
            (button!.Content, asked) = (ask(), Environment.TickCount64);
            over.Start();
        });
        over.Tick += (_, _) => Rest();
        button.PreviewKeyDown += (_, e) =>
        {
            if (e.Key != System.Windows.Input.Key.Escape || !over.IsEnabled) return;
            e.Handled = true;
            Rest();
        };
        button.Tag = (Action)Rest;
        return button;
    }

    public static void TakeBack(Button twice) => ((Action)twice.Tag)();

    /// <summary>In ms. Two clicks that are closer to each other are one that shook.</summary>
    public const int DoubleClick = 400;

    /// <summary>A line below something that is written: what is wrong with it, or empty.</summary>
    public static void Complain(TextBlock note, string problem)
    {
        note.Text = problem;
        note.SetResourceReference(TextBlock.ForegroundProperty, problem.Length > 0 ? "SystemFillColorCriticalBrush" : "TextFillColorSecondaryBrush");
    }

    public static ToggleSwitch Switch(bool on, Action<bool> changed)
    {
        var control = new ToggleSwitch { IsChecked = on, OnContent = T("On"), OffContent = T("Off"), LabelPosition = Wpf.Ui.Controls.ElementPlacement.Left };
        control.Checked += (_, _) => changed(true);
        control.Unchecked += (_, _) => changed(false);
        return control;
    }

    public static System.Windows.Controls.ComboBox Choice<TValue>(TValue current, Action<TValue> changed, params (string Text, TValue Value)[] items)
    {
        var box = new System.Windows.Controls.ComboBox { VerticalAlignment = VerticalAlignment.Center };
        Fill(box, current, items);
        box.SelectionChanged += (_, _) =>
        {
            if ((box.SelectedItem as ComboBoxItem)?.Tag is Chosen<TValue> chosen)
                changed(chosen.Value);
        };
        return box;
    }

    private sealed record Chosen<TValue>(TValue Value);

    public static void Fill<TValue>(System.Windows.Controls.ComboBox box, TValue current, IReadOnlyList<(string Text, TValue Value)> items)
    {
        box.Items.Clear();
        int selected = 0;
        for (int i = 0; i < items.Count; i++)
        {
            var item = new ComboBoxItem { Content = items[i].Text, Tag = new Chosen<TValue>(items[i].Value) };
            LocalizationService.SetSkipContentLocalization(item, true);
            box.Items.Add(item);
            if (EqualityComparer<TValue>.Default.Equals(items[i].Value, current))
                selected = i;
        }

        if (items.Count > 0)
            box.SelectedIndex = selected;
    }

    /// <summary>Two or three choices beside each other, as the tabs of OddSnap's history.</summary>
    public static StackPanel Tabs(string name, int selected, Action<int> changed, params string[] texts)
    {
        var row = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(-12, 0, 0, 0) };
        var group = name + Guid.NewGuid().ToString("N");
        for (int i = 0; i < texts.Length; i++)
        {
            int index = i;
            var tab = new RadioButton { Content = T(texts[i]), GroupName = group, IsChecked = i == selected }.Styled("SubTab");
            tab.Checked += (_, _) => changed(index);
            row.Children.Add(tab);
        }

        AutomationProperties.SetName(row, T(name));
        return row;
    }

    /// <summary>A pill under the selected one of <see cref="Tabs"/>.</summary>
    public static Grid WithIndicator(StackPanel tabs)
    {
        // Linux and the Mac have a box around the selected one instead, and their looks say so for OddSnap's history.
        if (System.Windows.Application.Current?.TryFindResource("#HistoryTabIndicator") is not null)
        {
            tabs.Margin = default;
            foreach (RadioButton tab in tabs.Children) tab.VerticalAlignment = VerticalAlignment.Center;
            return new Grid { HorizontalAlignment = System.Windows.HorizontalAlignment.Left, Children = { tabs } };
        }

        var pill = new System.Windows.Shapes.Rectangle { Width = 16, Height = 3, RadiusX = 1.5, RadiusY = 1.5, IsHitTestVisible = false, HorizontalAlignment = System.Windows.HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top };
        pill.SetResourceReference(System.Windows.Shapes.Shape.FillProperty, "ThemeAccentBrush");
        // The pill counts from the left of the tabs, which start a little further to the left.
        var both = new Grid { Margin = tabs.Margin, HorizontalAlignment = System.Windows.HorizontalAlignment.Left };
        tabs.Margin = default;
        both.Children.Add(tabs);
        both.Children.Add(pill);
        _ = new OddSnap.UI.Controls.SlidingIndicator(pill, tabs, Orientation.Horizontal);
        return both;
    }

    /// <summary>Opens a menu below the button. Null is a line between two groups.</summary>
    public static System.Windows.Controls.ContextMenu ShowMenu(FrameworkElement below, IEnumerable<MenuItem?> items)
    {
        // Not the font of the button below it: that one only has icons.
        var menu = new System.Windows.Controls.ContextMenu { FontSize = Sizes.Text };
        menu.SetResourceReference(System.Windows.Controls.Control.FontFamilyProperty, "UiFontFamily");
        menu.SetResourceReference(FrameworkElement.StyleProperty, "HistoryActionsMenuStyle");
        foreach (var item in items)
            menu.Items.Add(item is null ? new System.Windows.Controls.Separator() : item);
        (menu.PlacementTarget, menu.Placement) = (below, System.Windows.Controls.Primitives.PlacementMode.Bottom);
        menu.IsOpen = true;
        return menu;
    }

    /// <summary>A line of <see cref="ShowMenu"/>, with others behind it when there are some.</summary>
    public static MenuItem MenuLine(string text, Action? clicked, params MenuItem[] more)
    {
        var item = new MenuItem { Header = T(text) };
        item.SetResourceReference(FrameworkElement.StyleProperty, "HistoryActionsMenuItem");
        AutomationProperties.SetName(item, T(text));
        foreach (var one in more) item.Items.Add(one);
        if (clicked is not null) item.Click += (_, e) => { e.Handled = true; clicked(); };
        return item;
    }

    /// <summary>A clipboard. The icons of Linux and the Mac do not have one.</summary>
    public static Grid ClipboardIcon(string brush = "ThemeTextPrimaryBrush")
    {
        var board = new System.Windows.Shapes.Rectangle { Width = 14, Height = 16, RadiusX = 2.5, RadiusY = 2.5, StrokeThickness = 1.5, Margin = new Thickness(0, 2, 0, 0) };
        board.SetResourceReference(System.Windows.Shapes.Shape.StrokeProperty, brush);
        var clip = new System.Windows.Shapes.Rectangle { Width = 8, Height = 4, RadiusX = 1.5, RadiusY = 1.5, VerticalAlignment = VerticalAlignment.Top };
        clip.SetResourceReference(System.Windows.Shapes.Shape.FillProperty, brush);
        return new Grid { Width = 20, Height = 18, VerticalAlignment = VerticalAlignment.Center, Children = { board, clip } };
    }

    /// <summary>The keys of a shortcut, each as a small key.</summary>
    public static StackPanel Keys(string shortcut)
    {
        var row = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
        foreach (var key in OddSnap.Helpers.HotkeyFormatter.Split(OddSnap.Helpers.HotkeyFormatter.Shown(shortcut)))
        {
            var letter = Note(key);
            letter.Margin = default;
            LocalizationService.SetSkipContentLocalization(letter, true);
            (letter.HorizontalAlignment, letter.VerticalAlignment) = (System.Windows.HorizontalAlignment.Center, VerticalAlignment.Center);
            var cap = new Border { Child = letter, MinWidth = 24, Height = 24, Padding = new Thickness(6, 0, 6, 0), Margin = new Thickness(row.Children.Count > 0 ? 4 : 0, 0, 0, 0), CornerRadius = new CornerRadius(4), BorderThickness = new Thickness(1) };
            cap.SetResourceReference(Border.BackgroundProperty, "ControlFillColorSecondaryBrush");
            cap.SetResourceReference(Border.BorderBrushProperty, "ControlStrokeColorDefaultBrush");
            row.Children.Add(cap);
        }
        return row;
    }

    /// <summary>A name with its control behind it, for a line that wraps.</summary>
    public static StackPanel Named(string name, FrameworkElement control)
    {
        var label = Note(T(name));
        label.Margin = new Thickness(0, 0, 8, 0);
        label.VerticalAlignment = VerticalAlignment.Center;
        AutomationProperties.SetName(control, T(name));
        control.VerticalAlignment = VerticalAlignment.Center;
        return new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 4, 16, 4), Children = { label, control } };
    }

    /// <summary>The place of a picture: grey with an icon until it is there.</summary>
    public static Border Picture(double width, double height, string glyph, Task<BitmapSource?> loading)
    {
        var frame = new Border { Width = width, Height = height, CornerRadius = new CornerRadius(4), ClipToBounds = true, VerticalAlignment = VerticalAlignment.Top };
        frame.SetResourceReference(Border.BackgroundProperty, "ControlFillColorSecondaryBrush");
        var icon = Text(glyph, "SettingIconGlyph");
        icon.Opacity = 0.6;
        frame.Child = icon;
        _ = ShowAsync();
        return frame;

        async Task ShowAsync()
        {
            if (await loading is { } source)
                // As a background, because that one follows the round corners.
                (frame.Child, frame.Background) = (null, new System.Windows.Media.ImageBrush(source) { Stretch = System.Windows.Media.Stretch.UniformToFill });
        }
    }

    public static Image Logo(double size) => new() { Source = AppLogo.Picture, Width = size, Height = size };
}

/// <summary>The logo. After OddSnap's AppLogo.</summary>
internal static class AppLogo
{
    /// <summary>For title bars and the taskbar. The system picks the size it needs.</summary>
    public static BitmapFrame Icon { get; } = Load("odddownloader.ico");

    /// <summary>Without the tile around it, for inside a window: white on dark, and black on light.</summary>
    public static BitmapFrame Picture => Theme.IsDark ? OnDark.Value : OnLight.Value;

    /// <summary>With the tile, for the first start.</summary>
    public static BitmapFrame Tile => Load("odddownloader_tile.png");

    private static readonly Lazy<BitmapFrame> OnDark = new(() => Load("odddownloader_on_dark.png")), OnLight = new(() => Load("odddownloader_on_light.png"));

    private static BitmapFrame Load(string name) => BitmapFrame.Create(new Uri("pack://application:,,,/OddDownloader;component/Assets/" + name), BitmapCreateOptions.None, BitmapCacheOption.OnLoad);
}
