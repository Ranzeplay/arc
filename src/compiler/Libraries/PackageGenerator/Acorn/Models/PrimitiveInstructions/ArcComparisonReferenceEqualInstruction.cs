using Arc.Compiler.PackageGenerator.Common.Base;

namespace Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions
{
    internal class ArcComparisonReferenceEqualInstruction : ArcPrimitiveInstructionBase
    {
        public override byte[] Opcode => [0x13];
    }
}
