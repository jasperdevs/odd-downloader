using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media.Imaging;
using OddSnap.Services;
using Wpf.Ui.Controls;
using Button = Wpf.Ui.Controls.Button;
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

    /// <summary>One setting: an icon, its name, what it does, and the control for it.</summary>
    public static Border Setting(string glyph, string title, string about, FrameworkElement? control, UIElement? below = null)
    {
        var row = new Grid().Styled("SettingRow");
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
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
            if (AutomationProperties.GetName(control).Length == 0)
                AutomationProperties.SetName(control, T(title));
            if (about.Length > 0)
                AutomationProperties.SetHelpText(control, T(about));
            Grid.SetColumn(control, 2);
            row.Children.Add(control);
        }

        return Card(row);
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
