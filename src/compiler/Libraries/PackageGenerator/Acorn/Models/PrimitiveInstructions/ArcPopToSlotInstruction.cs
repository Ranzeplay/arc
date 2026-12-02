using Arc.Compiler.PackageGenerator.Common.Base;
using Arc.Compiler.PackageGenerator.Common.Models.Generation;
using Arc.Compiler.PackageGenerator.Common.Models.Intermediate;

namespace Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions
{
    internal class ArcPopToSlotInstruction(ArcDataSlot slot) : ArcPrimitiveInstructionBase
    {
        public override byte[] Opcode { get; } = [0x06];

        private ArcDataSlot Slot { get; } = slot;

        public override ArcPartialGenerationResult Encode(ArcGenerationSource source)
        {
            return new ArcPartialGenerationResult
            {
                GeneratedData = [.. Opcode, .. BitConverter.GetBytes(Slot.SlotId)],
            };
        }
    }
}
