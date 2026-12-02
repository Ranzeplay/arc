using Arc.Compiler.PackageGenerator.Common.Interfaces;
using Arc.Compiler.PackageGenerator.Acorn.Interfaces;

namespace Arc.Compiler.PackageGenerator.Acorn.Encoders
{
    internal class ArcBooleanEncoder : IArcConstantEncoder
    {
        public IEnumerable<byte> Encode(object o)
        {
            if (o is bool boolean)
            {
                return BitConverter.GetBytes(boolean);
            }
            else
            {
                throw new ArgumentException("Expected a boolean");
            }
        }
    }
}
