using System.Globalization;

namespace OddDownloader.Engine.Media;

/// <summary>Times as people type them: 90, 1:30, 1:02:03, 1:30.5.</summary>
public static class Times
{
    public static double? Read(string? text)
    {
        if (string.IsNullOrWhiteSpace(text)) return null;
        var parts = text.Trim().Replace(',', '.').Split(':');
        if (parts.Length > 3) return null;
        double total = 0;
        for (var i = 0; i < parts.Length; i++)
        {
            var last = i == parts.Length - 1;
            if (!double.TryParse(parts[i], last ? NumberStyles.AllowDecimalPoint : NumberStyles.None, CultureInfo.InvariantCulture, out var value)) return null;
            if (i > 0 && value >= 60) return null;
            total = total * 60 + value;
        }
        return total < 1_000_000 ? total : null;
    }

    public static string Say(double seconds)
    {
        var whole = (long)Math.Round(Math.Max(0, seconds));
        return whole >= 3600
            ? string.Create(CultureInfo.InvariantCulture, $"{whole / 3600}:{whole / 60 % 60:00}:{whole % 60:00}")
            : string.Create(CultureInfo.InvariantCulture, $"{whole / 60}:{whole % 60:00}");
    }
}

public static class Sizes
{
    /// <summary>As the system shows it: Windows counts a megabyte as 1024 × 1024, the others as a million.</summary>
    public static string Say(long bytes, CultureInfo? culture = null)
    {
        double step = OperatingSystem.IsWindows() ? 1024 : 1000;
        string[] units = ["B", "KB", "MB", "GB", "TB"];
        double value = Math.Max(0, bytes);
        var unit = 0;
        while (value >= step && unit < units.Length - 1) { value /= step; unit++; }
        var form = unit < 2 || value >= 100 ? "0" : value >= 10 ? "0" : "0.0";
        return value.ToString(form, culture ?? CultureInfo.CurrentCulture) + " " + units[unit];
    }
}
