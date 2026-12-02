namespace Arc.Compiler.PackageGenerator.Common.Interfaces;

public interface IArcByteEncodable
{
    public IEnumerable<byte> Encode();
}