using Arc.Compiler.PackageGenerator.Common.Interfaces;
using Arc.Compiler.PackageGenerator.Acorn.Interfaces;

namespace Arc.Compiler.PackageGenerator.Acorn.Encoders
{
    class ArcEmptyEncoder : IArcConstantEncoder
    {
        public IEnumerable<byte> Encode(object o) => [];
    }
}
