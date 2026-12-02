using Arc.Compiler.PackageGenerator.Common.Base;

namespace Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions
{
    class ArcReplaceStackTopInstruction : ArcPrimitiveInstructionBase
    {
        public override byte[] Opcode => [0x41];
    }
}
