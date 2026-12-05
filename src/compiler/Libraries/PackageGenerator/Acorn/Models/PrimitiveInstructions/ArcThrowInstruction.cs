using Arc.Compiler.PackageGenerator.Common.Base;

namespace Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions
{
    internal class ArcThrowInstruction : ArcPrimitiveInstructionBase
    {
        public override byte[] Opcode => [0x1b];
    }
}
