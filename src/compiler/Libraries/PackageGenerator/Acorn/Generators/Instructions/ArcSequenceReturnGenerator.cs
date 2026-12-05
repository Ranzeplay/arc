using Arc.Compiler.PackageGenerator.Common.Models.Generation;
using Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions;
using Arc.Compiler.PackageGenerator.Common.Models.Scope;
using Arc.Compiler.SyntaxAnalyzer.Models.Statements;

namespace Arc.Compiler.PackageGenerator.Acorn.Generators.Instructions
{
    internal class ArcSequenceReturnGenerator
    {
        public static ArcPartialGenerationResult Generate(ArcGenerationSource source, ArcStatementReturn stmt, ArcScopeTreeFunctionNodeBase baseFn)
        {
            var result = new ArcPartialGenerationResult();

            if (stmt.Expression is not null)
            {
                result.Append(ArcExpressionEvaluationGenerator.GenerateEvaluationCommand(source, stmt.Expression, baseFn));
            }
            result.Append(new ArcReturnFromFunctionInstruction(stmt.Expression is not null).Encode(source));

            return result;
        }
    }
}
