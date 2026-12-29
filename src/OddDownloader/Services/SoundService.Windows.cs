using System.IO;
using System.Media;

namespace OddSnap.Services;

/// <summary>OddSnap's own also reads sound files of any kind. OddDownloader only plays those it makes.</summary>
public static partial class SoundService
{
    public static byte[] LoadSoundFile(string path) => throw new NotSupportedException();

    private static void PlayAndWait(byte[] wav)
    {
        using var stream = new MemoryStream(wav);
        using var player = new SoundPlayer(stream);
        player.PlaySync();
    }
}
