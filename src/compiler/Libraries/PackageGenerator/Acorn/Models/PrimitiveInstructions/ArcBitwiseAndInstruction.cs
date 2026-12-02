using Arc.Compiler.PackageGenerator.Common.Base;

namespace Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions
{
    internal class ArcBitwiseAndInstruction : ArcPrimitiveInstructionBase
    {
        public override byte[] Opcode => [0x0f];
    }
}
