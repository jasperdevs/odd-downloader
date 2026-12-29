// What OddSnap's shared files expect from the rest of OddSnap, and OddDownloader has in its own way.
// docs-internal/SHARED-CODE.md lists them.

namespace OddSnap.Models
{
    /// <summary>The corner of the screen where OddSnap's previews appear. PopupWindowHelper names it.</summary>
    public enum ToastPosition { Right, Left, TopLeft, TopRight }

    /// <summary>OddSnap's sounds. Custom is a file of the person, which OddDownloader does not ask for.</summary>
    public enum SoundPack { Default, Soft, Retro, Shutter, Chime, Pop, Click, Arcade, Custom }

    /// <summary>UiScale reads its limits from OddSnap's settings.</summary>
    internal static class AppSettings
    {
        public const double DefaultUiScale = 1.0, MinUiScale = 0.8, MaxUiScale = 1.4;

        public static double NormalizeUiScale(double scale) =>
            Math.Clamp(double.IsFinite(scale) ? scale : DefaultUiScale, MinUiScale, MaxUiScale);
    }
}

namespace OddSnap.UI
{
    /// <summary>OddSnap keeps its windows out of its own screenshots. OddDownloader takes none.</summary>
    internal static class OddSnapUiCaptureVisibility
    {
        public static void Track(System.Windows.Window window) { }
    }

    /// <summary>The frame of windows on Linux and macOS knows this one, which has no buttons in its title bar there.</summary>
    internal abstract class WhatsNewWindow : System.Windows.Window;
}

namespace OddSnap.Services
{
    /// <summary>The log that the shared files write to: OddDownloader's own.</summary>
    public static class AppDiagnostics
    {
        public static void LogInfo(string context, string message) => OddDownloader.Services.Log.Write("INFO", context, message, null);
        public static void LogWarning(string context, string message, Exception? exception = null) => OddDownloader.Services.Log.Write("WARN", context, message, exception);
        public static void LogError(string context, Exception exception, string? message = null) => OddDownloader.Services.Log.Write("ERROR", context, message ?? "Unexpected.", exception);
    }
}
