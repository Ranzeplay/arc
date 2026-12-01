namespace Arc.Compiler.PackageGenerator.Ginkgo.Encoders;

internal static class ArcGinkgoPackageEncoder
{
    public static byte[] Encode(byte[] payload, bool compress, uint formatVersion)
    {
        var storedPayload = compress ? CompressZstd(payload) : payload;
        using var envelope = new MemoryStream();
        using var writer = new BinaryWriter(envelope);
        writer.Write("GINKGO\0\0"u8);
        writer.Write(formatVersion);
        writer.Write((byte)(compress ? 1 : 0));
        writer.Write(checked((ulong)payload.LongLength));
        writer.Write(checked((ulong)storedPayload.LongLength));
        writer.Write(storedPayload);
        return envelope.ToArray();
    }

    private static byte[] CompressZstd(byte[] payload)
    {
        using var compressor = new ZstdSharp.Compressor(3);
        return compressor.Wrap(payload).ToArray();
    }
}
