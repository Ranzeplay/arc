using Arc.Compiler.PackageGenerator.Common.Base;
using Arc.Compiler.PackageGenerator.Acorn.Base;
using Arc.Compiler.PackageGenerator.Common.Models.Intermediate;

namespace Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions
{
    internal class ArcSaveDataFromStackInstruction(ArcStackDataOperationDescriptor locator) : ArcStackDataInstructionBase(locator)
    {
        public override byte[] Opcode => [0x38];
    }
}
