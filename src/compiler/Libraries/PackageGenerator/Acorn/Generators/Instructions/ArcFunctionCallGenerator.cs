using Arc.Compiler.PackageGenerator.Acorn.Helpers;
using Arc.Compiler.PackageGenerator.Common.Models.Generation;
using Arc.Compiler.PackageGenerator.Common.Models.Intermediate;
using Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions;
using Arc.Compiler.PackageGenerator.Common.Models.Scope;
using Arc.Compiler.SyntaxAnalyzer.Models.Function;

namespace Arc.Compiler.PackageGenerator.Acorn.Generators.Instructions
{
    internal class ArcFunctionCallGenerator
    {
        public static ArcPartialGenerationResult Generate(ArcGenerationSource source, ArcFunctionCall funcCall, bool considerLambda, ArcScopeTreeFunctionNodeBase baseFn)
        {
            var result = new ArcPartialGenerationResult();

            foreach (var arg in funcCall.Arguments)
            {
                result.Append(ArcExpressionEvaluationGenerator.GenerateEvaluationCommand(source, arg.Expression, baseFn));
            }
            
            ulong funcId = 0;
            
            // We check if the function identifier is a local data slot, which indicates a lambda
            var lambdaDataSlot = source.LocalDataSlots.FirstOrDefault(lds => lds.Name.Equals(funcCall.Identifier.Name));
            if (considerLambda && funcCall.Identifier.Namespace == null && lambdaDataSlot != null)
            {
                // We keep funcId as 0 so that the function call instruction knows to call a lambda from a data slot
                // Then it will read symbol from stack top
                result.Append(new ArcLoadDataToStackInstruction(new (ArcDataSourceType.DataSlot, lambdaDataSlot.SlotId, false)).Encode(source));
            }
            else
            {
                var (actualFuncId, actualLogs) = ArcFunctionHelper.GetFunctionId(source, funcCall);
                if (actualLogs.Any())
                {
                    result.Logs.AddRange(actualLogs);
                }
                funcId = actualFuncId;
            }

            result.Append(new ArcFunctionCallInstruction(funcId, (uint)funcCall.Arguments.Count(), funcCall.SpecializedGenericTypes).Encode(source));

            return result;
        }
        
        // Make sure that the function symbol is already on stack top
        public static ArcPartialGenerationResult GenerateLambdaCall(ArcGenerationSource source, ArcFunctionCall funcCall, ArcScopeTreeFunctionNodeBase baseFn)
        {
            var result = new ArcPartialGenerationResult();

            foreach (var arg in funcCall.Arguments)
            {
                result.Append(ArcExpressionEvaluationGenerator.GenerateEvaluationCommand(source, arg.Expression, baseFn));
            }

            result.Append(new ArcFunctionCallInstruction(0, (uint)funcCall.Arguments.Count(), funcCall.SpecializedGenericTypes).Encode(source));

            return result;
        }
        
        public static ArcPartialGenerationResult GenerateMemberCall(ArcGenerationSource source, ArcFunctionCall funcCall,
            ArcScopeTreeGroupFunctionNode funcNode, ArcScopeTreeFunctionNodeBase caller)
        {
            var result = new ArcPartialGenerationResult();

            foreach (var arg in funcCall.Arguments)
            {
                result.Append(ArcExpressionEvaluationGenerator.GenerateEvaluationCommand(source, arg.Expression, caller));
            }

            result.Append(new ArcFunctionCallInstruction(funcNode.Id, (uint)funcNode.Parameters.Count(), funcCall.SpecializedGenericTypes).Encode(source));

            return result;
        }
    }
}
