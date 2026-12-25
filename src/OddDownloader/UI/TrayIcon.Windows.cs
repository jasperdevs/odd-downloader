using System.Drawing;
using System.Windows.Forms;
using System.Windows.Media.Imaging;
using Microsoft.Win32;
using OddDownloader.Services;
using static OddDownloader.UI.Parts;

namespace OddDownloader.UI;

internal sealed partial class TrayIcon
{
    private readonly NotifyIcon _icon;
    private readonly Icon _picture;

    public TrayIcon()
    {
        _picture = Draw();
        _icon = new NotifyIcon { Text = T("OddDownloader is downloading"), Icon = _picture, Visible = true };
        _icon.MouseClick += (_, e) =>
        {
            if (e.Button == MouseButtons.Left) Show();
            else if (e.Button == MouseButtons.Right) BuildMenu().ShowAtCursor();
        };
    }

    /// <summary>White or black, as the taskbar needs it.</summary>
    private static Icon Draw()
    {
        bool dark = Theme.IsDark;
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
            if (key?.GetValue("SystemUsesLightTheme") is int light)
                dark = light == 0;
        }
        catch (Exception e) when (e is System.IO.IOException or UnauthorizedAccessException or System.Security.SecurityException) { Log.Write("WARN", "tray", "No system theme.", e); }

        const int size = 32;
        using var stream = Application.GetResourceStream(new Uri("pack://application:,,,/OddDownloader;component/Assets/odddownloader_on_dark.png")).Stream;
        var frame = new BitmapImage();
        frame.BeginInit();
        frame.CacheOption = BitmapCacheOption.OnLoad;
        frame.DecodePixelWidth = size;
        frame.StreamSource = stream;
        frame.EndInit();
        var pixels = new byte[size * size * 4];
        new FormatConvertedBitmap(frame, System.Windows.Media.PixelFormats.Bgra32, null, 0).CopyPixels(pixels, size * 4, 0);
        using var bitmap = new Bitmap(size, size, System.Drawing.Imaging.PixelFormat.Format32bppArgb);
        var tint = dark ? Color.White : Color.Black;
        for (int i = 0; i < size * size; i++)
            bitmap.SetPixel(i % size, i / size, Color.FromArgb(pixels[i * 4 + 3], tint));
        nint handle = bitmap.GetHicon();
        try { return (System.Drawing.Icon)System.Drawing.Icon.FromHandle(handle).Clone(); }
        finally { OddSnap.Native.User32.DestroyIcon(handle); }
    }

    public void Dispose()
    {
        if (_disposed)
            return;
        _disposed = true;
        _icon.Visible = false;
        _icon.Dispose();
        _picture.Dispose();
    }
}
