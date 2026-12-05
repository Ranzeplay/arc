using Arc.Compiler.PackageGenerator.Common.Base;
using Arc.Compiler.PackageGenerator.Common.Interfaces;

namespace Arc.Compiler.PackageGenerator.Ginkgo.Metadata.Symbol;

public class ArcSymbol : IArcByteEncodable
{
    public uint Id { get; set; }
    
    public ArcSymbolType SymbolType  { get; set; }

    public required ArcSymbolBase Symbol { get; set; }
    
    public IEnumerable<byte> Encode()
    {
        return [(byte) SymbolType, ..Symbol.Encode()];
    }
}