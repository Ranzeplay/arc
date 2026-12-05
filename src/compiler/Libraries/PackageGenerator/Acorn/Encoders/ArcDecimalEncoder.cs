using Arc.Compiler.PackageGenerator.Common.Interfaces;
using Arc.Compiler.PackageGenerator.Acorn.Interfaces;

namespace Arc.Compiler.PackageGenerator.Acorn.Encoders
{
    internal class ArcDecimalEncoder : IArcConstantEncoder
    {
        public IEnumerable<byte> Encode(object o)
        {
            if (o is decimal dec)
            {
                return BitConverter.GetBytes((double)dec);
            }
            else
            {
                throw new ArgumentException("Expected a decimal");
            }
        }
    }
}
