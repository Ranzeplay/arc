using Arc.Compiler.PackageGenerator.Common.Helpers;
using Arc.Compiler.SyntaxAnalyzer.Models.Identifier;
﻿using Arc.Compiler.PackageGenerator.Acorn.Helpers;
using Arc.Compiler.PackageGenerator.Common.Models.Generation;
using Arc.Compiler.PackageGenerator.Common.Models.Intermediate;
using Arc.Compiler.PackageGenerator.Common.Models.Logging;
using Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions;
using Arc.Compiler.PackageGenerator.Common.Models.Scope;
using Arc.Compiler.SyntaxAnalyzer.Models.Components;
using Arc.Compiler.SyntaxAnalyzer.Models.Components.CallChain;
using Arc.Compiler.SyntaxAnalyzer.Models.Expression;
using Arc.Compiler.SyntaxAnalyzer.Models.Statements;
using Microsoft.Extensions.Logging;

namespace Arc.Compiler.PackageGenerator.Acorn.Generators.Instructions
{
    internal static class ArcAssignmentStatementGenerator
    {
        public static ArcPartialGenerationResult Generate(this ArcStatementAssign assign, ArcGenerationSource source, ArcScopeTreeFunctionNodeBase baseFn)
        {
            var result = new ArcPartialGenerationResult();

            var firstTerm = assign.CallChain.Terms.First();
            if (firstTerm.Value is ArcSelfReference && baseFn.Receiver is null)
            {
                result.Logs.Add(new ArcSourceLocatableLog(LogLevel.Error, 0,
                    "self is only available in an instance method", source.Name, firstTerm.Context));
                return result;
            }

            if (assign.CallChain.Terms.LastOrDefault()?.Value is not ArcFlexibleIdentifier &&
                !(assign.CallChain.Terms.Count() == 1 && firstTerm.Value is ArcSelfReference))
            {
                result.Logs.Add(new ArcSourceLocatableLog(LogLevel.Error, 0, "Invalid assignment target", source.Name, assign.CallChain.Context));
                return result;
            }

            // Handle lhs
            var lhsResult = GenerateLhs(assign.CallChain, source, baseFn);

            // Handle rhs
            var rhsResult = GenerateRhs(assign.Expression, source, baseFn);

            // Combine the results
            result.Append(rhsResult);
            result.Append(lhsResult);

            return result;
        }

        private static ArcPartialGenerationResult GenerateLhs(ArcCallChain lhs, ArcGenerationSource source, ArcScopeTreeFunctionNodeBase baseFn)
        {
            // Handle the first element of the call chain since it is from a data slot
            var firstTerm = lhs.Terms.First();
            var initialSlot = source.LocalDataSlots
                .First(s => firstTerm.Value is ArcSelfReference
                    ? ReferenceEquals(s.DeclarationDescriptor, baseFn.Receiver!.DataType)
                    : firstTerm.Value is ArcFlexibleIdentifier identifier && s.Name == identifier.Name);

            bool isDirectAssignment = lhs.Terms.Count() == 1 && !lhs.Terms.First().Indices.Any();
            return isDirectAssignment ?
                // If lhs has only one term, and it is being accessed direcly, then we can directly put the value into the slot
                GenerateLhsDirectAssignment(initialSlot, source) :
                GenerateLhsComplexAssignment(lhs, source, baseFn);
        }

        private static ArcPartialGenerationResult GenerateLhsDirectAssignment(ArcDataSlot slot, ArcGenerationSource source)
        {
            var result = new ArcPartialGenerationResult();
            var pushSlotDesc = new ArcStackDataOperationDescriptor(ArcDataSourceType.DataSlot, slot.SlotId, false);
            result.Append(new ArcSaveDataFromStackInstruction(pushSlotDesc).Encode(source));

            return result;
        }

        private static ArcPartialGenerationResult GenerateLhsComplexAssignment(ArcCallChain callChain, ArcGenerationSource source, ArcScopeTreeFunctionNodeBase baseFn)
        {
            var firstTerm = callChain.Terms.First();
            var initialSlot = source.LocalDataSlots
                .First(s => firstTerm.Value is ArcSelfReference
                    ? ReferenceEquals(s.DeclarationDescriptor, baseFn.Receiver!.DataType)
                    : firstTerm.Value is ArcFlexibleIdentifier identifier && s.Name == identifier.Name);
            var currentDataType = ArcDataTypeHelper.GetDataType(source, initialSlot.DeclarationDescriptor.SyntaxTree.DataType);

            var result = new ArcPartialGenerationResult();

            var firstSlotStackOperation = new ArcStackDataOperationDescriptor(ArcDataSourceType.DataSlot, initialSlot.SlotId, false);
            result.Append(new ArcLoadDataToStackInstruction(firstSlotStackOperation).Encode(source));

            foreach (var expr in firstTerm.Indices)
            {
                result.Append(ArcExpressionEvaluationGenerator.GenerateEvaluationCommand(source, expr, baseFn));

                var arrayOperationDesc = new ArcStackDataOperationDescriptor(ArcDataSourceType.ArrayElement, 0, true);
                result.Append(new ArcLoadDataToStackInstruction(arrayOperationDesc).Encode(source));
            }

            // Handle the rest of the call chain since it is from the stack top
            foreach (var term in callChain.Terms.Skip(1))
            {
                if (currentDataType == null)
                {
                    result.Logs.Add(new ArcSourceLocatableLog(LogLevel.Error, 0, "Invalid field sequence since there is no matching data type", source.Name, term.Context));
                    break;
                }

                if (currentDataType.ResolvedType is ArcComplexType)
                {
                    var groupType = ArcDataTypeHelper.GetDataTypeNode(source, currentDataType.ResolvedType)!.ComplexTypeGroup!;
                    var field = term.Value is ArcFlexibleIdentifier identifier
                        ? ArcGroupHelper.ResolveField(groupType, identifier.Name, source) : null;

                    if (field == null)
                    {
                        result.Logs.Add(new ArcSourceLocatableLog(LogLevel.Error, 0, "Field not found", source.Name, term.Context));
                        break;
                    }

                    var stackOperation = new ArcStackDataOperationDescriptor(ArcDataSourceType.Field, field.Id, true);
                    result.Append(new ArcLoadDataToStackInstruction(stackOperation).Encode(source));

                    foreach (var expr in term.Indices)
                    {
                        result.Append(ArcExpressionEvaluationGenerator.GenerateEvaluationCommand(source, expr, baseFn));

                        var arrayOperationDesc = new ArcStackDataOperationDescriptor(ArcDataSourceType.ArrayElement, 0, false);
                        result.Append(new ArcLoadDataToStackInstruction(arrayOperationDesc).Encode(source));
                    }

                    currentDataType = ArcDataTypeHelper.GetDataTypeNode(source, field.DataType.Type);
                }
                else
                {
                    result.Logs.Add(new ArcSourceLocatableLog(LogLevel.Error, 0, "Base type does not have further fields", source.Name, term.Context));
                }
            }

            // If lhs has more than one term, then the lhs should be a reference in the stack top
            result.Append(new ArcReplaceStackTopInstruction().Encode(source));

            return result;
        }

        private static ArcPartialGenerationResult GenerateRhs(ArcExpression expression, ArcGenerationSource source, ArcScopeTreeFunctionNodeBase baseFn)
        {
            var rhsResult = ArcExpressionEvaluationGenerator.GenerateEvaluationCommand(
                source,
                expression,
                baseFn
            );
            return rhsResult;
        }
    }
}
