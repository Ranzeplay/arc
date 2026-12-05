using Arc.Compiler.PackageGenerator.Common.Base;

namespace Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions
{
    internal class ArcBitwiseOrInstruction : ArcPrimitiveInstructionBase
    {
        public override byte[] Opcode => [0x10];
    }
}
