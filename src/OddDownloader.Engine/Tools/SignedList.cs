using System.Buffers.Binary;
using System.Security.Cryptography;

namespace OddDownloader.Engine.Tools;

/// <summary>
/// Checks the signature of yt-dlp's list of checksums against yt-dlp's own public key, which is part of this program.
/// It reads only what that key makes: OpenPGP version 4, RSA, a signature next to the file. Anything else is refused.
/// </summary>
public static class SignedList
{
    /// <summary>The key yt-dlp publishes as public.key: AC0C BBE6 848D 6A87 3464 AF4E 57CF 6593 3B5A 7581.</summary>
    public const string YtDlpFingerprint = "AC0CBBE6848D6A873464AF4E57CF65933B5A7581";

    private static readonly Lazy<RSAParameters> YtDlpKey = new(() =>
    {
        using var stream = typeof(SignedList).Assembly.GetManifestResourceStream("Keys/yt-dlp.asc")
            ?? throw new InvalidOperationException("The key of yt-dlp is missing.");
        using var reader = new StreamReader(stream);
        return ReadKey(Unarmor(reader.ReadToEnd()), YtDlpFingerprint);
    });

    public static bool IsFromYtDlp(byte[] data, byte[] signature)
    {
        try { return Verify(data, signature, YtDlpKey.Value); }
        catch (Exception e) when (e is CryptographicException or InvalidDataException or IndexOutOfRangeException or ArgumentException) { return false; }
    }

    private static bool Verify(byte[] data, byte[] signature, RSAParameters key)
    {
        var (tag, start, length) = Packet(signature, 0);
        if (tag != 2) throw new InvalidDataException("Not a signature.");
        var body = signature.AsSpan(start, length);

        // Version 4, over a file as it is (type 0), RSA.
        if (body[0] != 4 || body[1] != 0 || body[2] != 1) return false;
        HashAlgorithmName? algorithm = body[3] switch
        {
            8 => HashAlgorithmName.SHA256,
            9 => HashAlgorithmName.SHA384,
            10 => HashAlgorithmName.SHA512,
            _ => null,
        };
        if (algorithm is null) return false;

        var hashedLength = BinaryPrimitives.ReadUInt16BigEndian(body[4..]);
        var signedPart = body[..(6 + hashedLength)];
        var position = 6 + hashedLength;
        position += 2 + BinaryPrimitives.ReadUInt16BigEndian(body[position..]);
        position += 2; // The first two bytes of the hash, which say nothing the signature does not.
        var value = Number(body, ref position);

        var ending = new byte[6];
        ending[0] = 4;
        ending[1] = 0xFF;
        BinaryPrimitives.WriteUInt32BigEndian(ending.AsSpan(2), (uint)signedPart.Length);

        using var hash = IncrementalHash.CreateHash(algorithm.Value);
        hash.AppendData(data);
        hash.AppendData(signedPart);
        hash.AppendData(ending);

        using var rsa = RSA.Create(key);
        var full = new byte[key.Modulus!.Length];
        if (value.Length > full.Length) return false;
        value.CopyTo(full.AsSpan(full.Length - value.Length));
        return rsa.VerifyHash(hash.GetHashAndReset(), full, algorithm.Value, RSASignaturePadding.Pkcs1);
    }

    /// <summary>Takes the first key of the file, and only when its fingerprint is the expected one.</summary>
    private static RSAParameters ReadKey(byte[] file, string fingerprint)
    {
        var (tag, start, length) = Packet(file, 0);
        if (tag != 6) throw new InvalidDataException("Not a public key.");
        var body = file.AsSpan(start, length);
        if (body[0] != 4 || body[5] != 1) throw new InvalidDataException("Not an RSA key of version 4.");

        var framed = new byte[3 + length];
        framed[0] = 0x99;
        BinaryPrimitives.WriteUInt16BigEndian(framed.AsSpan(1), (ushort)length);
        body.CopyTo(framed.AsSpan(3));
#pragma warning disable CA5350 // The fingerprint of a version 4 key is defined as SHA-1.
        if (Convert.ToHexString(SHA1.HashData(framed)) != fingerprint) throw new InvalidDataException("A different key.");
#pragma warning restore CA5350

        var position = 6;
        return new RSAParameters { Modulus = Number(body, ref position).ToArray(), Exponent = Number(body, ref position).ToArray() };
    }

    private static ReadOnlySpan<byte> Number(ReadOnlySpan<byte> body, ref int position)
    {
        var bytes = (BinaryPrimitives.ReadUInt16BigEndian(body[position..]) + 7) / 8;
        var value = body.Slice(position + 2, bytes);
        position += 2 + bytes;
        return value;
    }

    private static (int Tag, int Start, int Length) Packet(byte[] file, int at)
    {
        var head = file[at];
        if ((head & 0x80) == 0) throw new InvalidDataException("Not OpenPGP.");
        if ((head & 0x40) != 0)
        {
            var tag = head & 0x3F;
            int first = file[at + 1];
            if (first < 192) return (tag, at + 2, first);
            if (first < 224) return (tag, at + 3, ((first - 192) << 8) + file[at + 2] + 192);
            if (first == 255) return (tag, at + 6, (int)BinaryPrimitives.ReadUInt32BigEndian(file.AsSpan(at + 2)));
            throw new InvalidDataException("A packet in pieces.");
        }

        var old = (head >> 2) & 0x0F;
        return (head & 3) switch
        {
            0 => (old, at + 2, file[at + 1]),
            1 => (old, at + 3, BinaryPrimitives.ReadUInt16BigEndian(file.AsSpan(at + 1))),
            2 => (old, at + 5, (int)BinaryPrimitives.ReadUInt32BigEndian(file.AsSpan(at + 1))),
            _ => throw new InvalidDataException("A packet without a length."),
        };
    }

    private static byte[] Unarmor(string text)
    {
        var lines = text.Replace("\r", "").Split('\n');
        var begin = Array.FindIndex(lines, l => l.StartsWith("-----BEGIN", StringComparison.Ordinal));
        var end = Array.FindIndex(lines, l => l.StartsWith("-----END", StringComparison.Ordinal));
        var blank = Array.FindIndex(lines, begin, string.IsNullOrWhiteSpace);
        // The line that starts with "=" is a checksum of the text, not a part of the key.
        return Convert.FromBase64String(string.Concat(lines[(blank + 1)..end].Where(l => !l.StartsWith('='))));
    }
}
