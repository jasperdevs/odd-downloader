namespace OddDownloader.Engine.Queue;

/// <summary>
/// What yt-dlp said about the links of the last minutes, word for word, so that a download does not have to ask the site
/// the same thing again. Only in memory, never when a sign-in was used, and not for long: the addresses in it run out.
/// </summary>
internal sealed class Answers(TimeProvider clock)
{
    internal static readonly TimeSpan Longest = TimeSpan.FromMinutes(5);
    private const int MostLetters = 8_000_000;
    private readonly Lock _lock = new();
    private readonly List<(string Link, string Json, DateTimeOffset At)> _all = [];

    public void Keep(string link, string json)
    {
        lock (_lock)
        {
            Clean(link);
            if (json.Length > MostLetters) return;
            _all.Add((link, json, clock.GetUtcNow()));
            while (_all.Sum(a => (long)a.Json.Length) > MostLetters) _all.RemoveAt(0);
        }
    }

    public string? Find(string link)
    {
        lock (_lock) { Clean(null); return _all.Find(a => a.Link == link).Json; }
    }

    public void Forget(string link) { lock (_lock) Clean(link); }

    private void Clean(string? link) => _all.RemoveAll(a => a.Link == link || clock.GetUtcNow() - a.At > Longest || a.At > clock.GetUtcNow());
}
