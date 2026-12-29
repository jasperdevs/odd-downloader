using System.IO;
using NAudio.Wave;

namespace OddSnap.Services;

/// <summary>What OddSnap's speakers for Linux and macOS are built on. Its own file also records.</summary>
internal interface ISoundStream : IDisposable
{
    void Read(byte[] buffer);
    void Write(byte[] buffer, int count);
    void Drain();
    void Clear();
}

internal enum SoundSource { Speaker, Microphone, Desktop }

public static class AudioService
{
    public sealed record AudioDevice(string Id, string Name, bool IsInput);
}

public static partial class SoundService
{
    public static byte[] LoadSoundFile(string path) => throw new NotSupportedException();

    private static void PlayAndWait(byte[] wav)
    {
        // The tests of this version also run on Windows, where it has no speaker.
        if (OperatingSystem.IsWindows())
            return;
        using var reader = new WaveFileReader(new MemoryStream(wav));
        using ISoundStream stream = OperatingSystem.IsMacOS()
            ? Platform.Mac.MacSound.Open(SoundSource.Speaker, reader.WaveFormat, null) : new Platform.Linux.PulseSound(SoundSource.Speaker, reader.WaveFormat, null);
        var buffer = new byte[reader.WaveFormat.BlockAlign * 2048];
        for (int read; (read = reader.Read(buffer, 0, buffer.Length)) > 0;)
            stream.Write(buffer, read);
        stream.Drain();
    }
}

/// <summary>Lists microphones and speakers for OddSnap's recordings. OddDownloader asks for neither.</summary>
internal static class ProcessRunner
{
    public static Task<(int ExitCode, string StdOut)> RunAsync(string program, string[] arguments, CancellationToken stop) => Task.FromResult((1, ""));
}
