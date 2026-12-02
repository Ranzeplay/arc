using Arc.Compiler.PackageGenerator.Common.Base;

namespace Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions
{
    internal class ArcMultiplyInstruction : ArcPrimitiveInstructionBase
    {
        public override byte[] Opcode => [0x09];
    }
}
