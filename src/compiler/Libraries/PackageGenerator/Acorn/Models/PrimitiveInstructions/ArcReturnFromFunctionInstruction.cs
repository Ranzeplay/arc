using Arc.Compiler.PackageGenerator.Common.Base;
using Arc.Compiler.PackageGenerator.Common.Models.Generation;

namespace Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions
{
    internal class ArcReturnFromFunctionInstruction(bool withReturnValue) : ArcPrimitiveInstructionBase
    {
        public override byte[] Opcode => [0x35];

        public bool WithReturnValue { get; } = withReturnValue;

        public override ArcPartialGenerationResult Encode(ArcGenerationSource source)
        {
            return new()
            {
                GeneratedData = [.. Opcode, (byte)(WithReturnValue ? 0x01 : 0x00)],
            };
        }
    }
}
