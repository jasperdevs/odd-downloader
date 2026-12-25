using System.Globalization;

namespace OddDownloader.Services;

/// <summary>Times of the day, for downloads that start later.</summary>
internal static class Clock
{
    /// <summary>The next time that a clock shows this, today or tomorrow, or null when it is no time. "23:30", "7", "7:05 pm".</summary>
    public static DateTimeOffset? Next(string text, DateTimeOffset? now = null)
    {
        var typed = text.Trim().ToLowerInvariant().Replace('.', ':');
        var half = typed.EndsWith("am", StringComparison.Ordinal) ? "am" : typed.EndsWith("pm", StringComparison.Ordinal) ? "pm" : "";
        var parts = typed[..^half.Length].Trim().Split(':');
        // "2130" and "930", as many people write it.
        if (parts is [{ Length: 3 or 4 } both] && both.All(char.IsAsciiDigit)) parts = [both[..^2], both[^2..]];
        if (parts.Length > 2 || !int.TryParse(parts[0], NumberStyles.None, CultureInfo.InvariantCulture, out var hour)) return null;
        var minute = 0;
        if (parts.Length == 2 && (parts[1].Length != 2 || !int.TryParse(parts[1], NumberStyles.None, CultureInfo.InvariantCulture, out minute))) return null;
        if (half.Length > 0)
        {
            if (hour is < 1 or > 12) return null;
            hour = hour % 12 + (half == "pm" ? 12 : 0);
        }
        if (hour > 23 || minute > 59) return null;
        var today = (now ?? DateTimeOffset.Now).LocalDateTime;
        var next = today.Date.AddHours(hour).AddMinutes(minute);
        return new DateTimeOffset(DateTime.SpecifyKind(next > today ? next : next.AddDays(1), DateTimeKind.Local));
    }

    /// <summary>A time to begin with, as it is written here, and in a way that <see cref="Next"/> can read.</summary>
    public static string Late { get; } = Say(DateTimeOffset.Now.Date.AddHours(23)) is var usual && Next(usual) is not null ? usual : "23:00";

    /// <summary>"23:30", or "11:30 PM" where people write it like that.</summary>
    public static string Say(DateTimeOffset at) => at.LocalDateTime.ToString("t", CultureInfo.CurrentCulture);
}
