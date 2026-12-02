using Arc.Compiler.PackageGenerator.Common.Base;
using Arc.Compiler.PackageGenerator.Common.Models.Generation;
using Arc.Compiler.PackageGenerator.Common.Models.Intermediate;

namespace Arc.Compiler.PackageGenerator.Acorn.Base
{
    internal abstract class ArcStackDataInstructionBase(ArcStackDataOperationDescriptor locator) : ArcPrimitiveInstructionBase
    {
        public ArcStackDataOperationDescriptor OperationDescriptor { get; set; } = locator;

        public override ArcPartialGenerationResult Encode(ArcGenerationSource source)
        {
            return new ArcPartialGenerationResult
            {
                GeneratedData = [
                    ..Opcode,
                    (byte)OperationDescriptor.Source,
                    ..BitConverter.GetBytes(OperationDescriptor.LocationId),
                    (byte)(OperationDescriptor.Overwrite ? 0x01 : 0x00),
                ],
            };
        }
    }
}
