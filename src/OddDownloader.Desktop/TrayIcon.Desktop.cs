using System.IO;
using Avalonia.Controls;
using SkiaSharp;
using static OddDownloader.UI.Parts;
using AvaloniaTray = Avalonia.Controls.TrayIcon;

namespace OddDownloader.UI;

/// <summary>In the menu bar on macOS, and in the panel on Linux, with the menu of the system. After OddSnap's.</summary>
internal sealed partial class TrayIcon
{
    private readonly AvaloniaTray _icon = new();
    private readonly NativeMenu _menu = new();

    public TrayIcon()
    {
        MacOSProperties.SetIsTemplateIcon(_icon, true);
        _icon.Clicked += (_, _) => Show();
        _icon.Menu = _menu;
        _icon.ToolTipText = T("OddDownloader is downloading");
        _icon.Icon = Draw();
        _menu.NeedsUpdate += (_, _) => BuildMenu().PutInto(_menu);
        // Its actions are set right after this, and panels that never ask need a menu too.
        System.Windows.Application.Current!.Dispatcher.BeginInvoke(() => { if (!_disposed) BuildMenu().PutInto(_menu); });
        _icon.IsVisible = true;
        AvaloniaTray.SetIcons(Avalonia.Application.Current!, [_icon]);
    }

    private static WindowIcon Draw()
    {
        // The menu bar of macOS colors it by itself. The panel of GNOME is always dark.
        bool dark = OddSnap.Toolkit.Desktop.Current.IsDark || (Environment.GetEnvironmentVariable("XDG_CURRENT_DESKTOP") ?? "").Contains("GNOME", StringComparison.OrdinalIgnoreCase);
        const int size = 64;
        using var stream = System.Windows.Application.GetResourceStream(new Uri("pack://application:,,,/OddDownloader;component/Assets/odddownloader_on_dark.png", UriKind.Absolute)).Stream;
        using var logo = SKImage.FromEncodedData(stream);
        using var surface = SKSurface.Create(new SKImageInfo(size, size, SKColorType.Rgba8888, SKAlphaType.Premul));
        using var tint = new SKPaint { IsAntialias = true, ColorFilter = SKColorFilter.CreateBlendMode(dark && !OperatingSystem.IsMacOS() ? SKColors.White : SKColors.Black, SKBlendMode.SrcIn) };
        surface.Canvas.DrawImage(logo, new SKRect(0, 0, size, size), new SKSamplingOptions(SKCubicResampler.Mitchell), tint);
        using var picture = surface.Snapshot();
        using var data = picture.Encode(SKEncodedImageFormat.Png, 100);
        return new WindowIcon(new MemoryStream(data.ToArray()));
    }

    public void Dispose()
    {
        if (_disposed)
            return;
        _disposed = true;
        _icon.IsVisible = false;
        AvaloniaTray.GetIcons(Avalonia.Application.Current!)?.Remove(_icon);
        _icon.Dispose();
    }
}
