using Arc.Compiler.PackageGenerator.Common.Interfaces;
using Arc.Compiler.PackageGenerator.Acorn.Interfaces;

namespace Arc.Compiler.PackageGenerator.Acorn.Encoders
{
    internal class ArcIntegerEncoder : IArcConstantEncoder
    {
        public IEnumerable<byte> Encode(object o)
        {
            if (o is long integer)
            {
                return BitConverter.GetBytes(integer);
            }
            else
            {
                throw new ArgumentException("Expected an integer");
            }
        }
    }
}
