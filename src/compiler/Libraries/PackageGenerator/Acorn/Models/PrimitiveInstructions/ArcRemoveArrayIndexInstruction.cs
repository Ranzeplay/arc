using Arc.Compiler.PackageGenerator.Common.Base;

namespace Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions
{
    class ArcRemoveArrayIndexInstruction : ArcPrimitiveInstructionBase
    {
        public override byte[] Opcode => [0x44];
    }
}
