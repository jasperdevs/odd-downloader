using OddDownloader.Engine.Queue;
using OddSnap.Models;
using OddSnap.Services;

namespace OddDownloader.Services;

/// <summary>OddSnap's sounds, for downloads: the one of an upload that starts or is done, and the one of an error.</summary>
internal static class Sounds
{
    // The videos of a list can end one right after the other.
    private static readonly TimeSpan Quiet = TimeSpan.FromSeconds(1.5);
    private static readonly Lock Gate = new();
    private static DateTime _last;

    public static void Use(SoundChoice choice)
    {
        SoundService.Muted = choice == SoundChoice.Off;
        SoundService.SetPack(Enum.TryParse<SoundPack>(choice.ToString(), out var pack) ? pack : SoundPack.Default);
    }

    public static void Started() => Play(SoundService.PlayUploadStartSound);
    public static void Ended(Job job) => Play(job.State == JobState.Done ? SoundService.PlayUploadDoneSound : SoundService.PlayErrorSound, always: job.State != JobState.Done);

    /// <summary>For the settings: what a finished download sounds like.</summary>
    public static void Preview() => Play(SoundService.PlayUploadDoneSound, always: true);

    private static void Play(Action play, bool always = false)
    {
        lock (Gate)
        {
            if (!always && DateTime.UtcNow - _last < Quiet)
                return;
            _last = DateTime.UtcNow;
        }
        // The first time a sound is made takes a moment.
        _ = Task.Run(play);
    }

    public static void Close() => SoundService.Shutdown();
}
