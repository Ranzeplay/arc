using Arc.Compiler.PackageGenerator.Common.Base;
using Arc.Compiler.PackageGenerator.Common.Models.Generation;
using Arc.Compiler.PackageGenerator.Common.Models.Relocation;

namespace Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions
{
    internal class ArcUnconditionalJumpInstruction(ArcRelocationTarget target) : ArcPrimitiveInstructionBase
    {
        public override byte[] Opcode => [0x21];

        public ArcRelocationTarget Target { get; set; } = target;

        public override ArcPartialGenerationResult Encode(ArcGenerationSource source)
        {
            Target.Location = 1;
            return new ArcPartialGenerationResult
            {
                GeneratedData = [.. Opcode, .. BitConverter.GetBytes((long)0)],
                RelocationTargets = [
                    Target
                ],
            };
        }
    }
}
