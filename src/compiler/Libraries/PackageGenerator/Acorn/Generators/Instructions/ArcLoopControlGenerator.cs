using Arc.Compiler.PackageGenerator.Common.Models.Generation;
using Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions;
using Arc.Compiler.PackageGenerator.Common.Models.Relocation;

namespace Arc.Compiler.PackageGenerator.Acorn.Generators.Instructions
{
    internal class ArcLoopControlGenerator
    {
        public static ArcPartialGenerationResult GenerateBreak(ArcGenerationSource source)
        {
            var result = new ArcPartialGenerationResult();

            var jumpCommand = new ArcUnconditionalJumpInstruction(new()
            {
                TargetType = ArcRelocationTargetType.Label,
                Parameter = 1,
                Label = ArcRelocationLabelType.EndLoopBlock,
                Layer = Guid.Empty,
            });

            result.Append(jumpCommand.Encode(source));

            return result;
        }

        public static ArcPartialGenerationResult GenerateContinue(ArcGenerationSource source)
        {
            var result = new ArcPartialGenerationResult();

            var jumpCommand = new ArcUnconditionalJumpInstruction(new()
            {
                TargetType = ArcRelocationTargetType.Label,
                Parameter = -1,
                Label = ArcRelocationLabelType.BeginLoopBlock,
                Layer = Guid.Empty,
            });

            result.Append(jumpCommand.Encode(source));

            return result;
        }
    }
}
