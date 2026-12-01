using Arc.Compiler.SyntaxAnalyzer.Models.Blocks;
using Arc.Compiler.SyntaxAnalyzer.Models.Statements;

namespace Arc.Compiler.PackageGenerator.Ginkgo.Generator;

internal static class ArcFunctionReturnAnalyzer
{
    public static bool CanFallThrough(ArcBlockSequentialExecution body)
    {
        foreach (var step in body.ExecutionSteps)
        {
            if (step is ArcStatementReturn)
                return false;

            if (step is ArcBlockIf conditional && conditional.ElseBody is not null &&
                conditional.ConditionalBlocks.All(branch => !CanFallThrough(branch.Body)) &&
                !CanFallThrough(conditional.ElseBody))
                return false;
        }

        return true;
    }
}
