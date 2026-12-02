using Arc.Compiler.PackageGenerator.Common.Base;
using Arc.Compiler.PackageGenerator.Common.Models.Generation;
using Arc.Compiler.PackageGenerator.Common.Models.Relocation;

namespace Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions
{
    internal class ArcLabellingInstruction(ArcRelocationLabelType labelType, string name, Guid relocationLayer) : ArcPrimitiveInstructionBase
    {
        public override byte[] Opcode => [0x33];

        public ArcRelocationLabel Label { get; } = new()
        {
            Name = name,
            Type = labelType,
            Location = 0,
            Layer = relocationLayer
        };

        public override ArcPartialGenerationResult Encode(ArcGenerationSource source)
        {
            return new()
            {
                GeneratedData = [.. Opcode],
                RelocationLabels = [Label]
            };
        }
    }
}
