using Arc.Compiler.PackageGenerator.Common.Interfaces;

namespace Arc.Compiler.PackageGenerator.Common.Base;

public abstract class ArcSymbolBase : IArcByteEncodable
{
    public abstract IEnumerable<byte> Encode();
}