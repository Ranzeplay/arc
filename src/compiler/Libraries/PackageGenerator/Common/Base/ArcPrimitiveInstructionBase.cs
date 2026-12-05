using Arc.Compiler.PackageGenerator.Common.Models.Generation;

namespace Arc.Compiler.PackageGenerator.Common.Base
{
    public abstract class ArcPrimitiveInstructionBase
    {
        public abstract byte[] Opcode { get; }

        public virtual ArcPartialGenerationResult Encode(ArcGenerationSource source)
        {
            return new ArcPartialGenerationResult
            {
                GeneratedData = [.. Opcode],
            };
        }
    }
}
