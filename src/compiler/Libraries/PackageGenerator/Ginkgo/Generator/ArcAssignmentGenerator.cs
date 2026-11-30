using Antlr4.Runtime;
using Arc.Compiler.PackageGenerator.Ginkgo.Instruction;
using Arc.Compiler.PackageGenerator.Ginkgo.Metadata.Data;
using Arc.Compiler.PackageGenerator.Ginkgo.Transformation;
using Arc.Compiler.PackageGenerator.Models.Relocation;
using Arc.Compiler.SyntaxAnalyzer.Interfaces;
using Arc.Compiler.SyntaxAnalyzer.Models.Components.CallChain;
using Arc.Compiler.SyntaxAnalyzer.Models.Data;
using Arc.Compiler.SyntaxAnalyzer.Models.Identifier;
using Arc.Compiler.SyntaxAnalyzer.Models.Statements;
using Microsoft.Extensions.Logging;

namespace Arc.Compiler.PackageGenerator.Ginkgo.Generator;

public static class ArcAssignmentGenerator
{
    public static ArcGinkgoInstructionGenerationResult Generate(
        ref ArcFunctionGenerationContext ctx, ArcStatementAssign syntax)
    {
        var terms = syntax.CallChain.Terms.ToList();
        if (syntax.CallChain.ConstructorCall is not null || terms.Count == 0 ||
            terms[0].Value is not (ArcFlexibleIdentifier or ArcSelfReference) ||
            terms.Skip(1).Any(t => t.Value is not ArcFlexibleIdentifier))
        {
            return Error(ctx, "Invalid assignment target", syntax);
        }
        
        var result = new ArcGinkgoInstructionGenerationResult();
        var assignmentTarget = terms[0].Value switch
        {
            ArcSelfReference => ctx.Receiver,
            ArcFlexibleIdentifier identifier => ctx.GetImplicitRegister(identifier.Name),
            _ => throw new InvalidOperationException("Invalid assignment target"),
        };
        if (assignmentTarget is null)
        {
            return Error(ctx, terms[0].Value is ArcSelfReference
                ? "self is only available in an instance method" : "Unknown assignment target", terms.First());
        }
        
        // Early detection and report
        if (assignmentTarget.Instance.Mutability == ArcMutability.Constant && terms.Count == 1 &&
            !terms[0].Indices.Any())
        {
            return Error(ctx, "Cannot assign to a constant", terms.First());
        }

        var targetType = assignmentTarget.Instance;
        uint? fieldId = null;
        ArcImplicitRegister? arrayTarget = null;
        ArcImplicitRegister? arrayIndex = null;
        for (var termIndex = 0; termIndex < terms.Count; termIndex++)
        {
            var term = terms[termIndex];
            var isFinalTerm = termIndex == terms.Count - 1;
            if (termIndex > 0)
            {
                var type = ArcDataTypeHelper.GetDataTypeNode(ctx, assignmentTarget.Instance.Type.ResolvedType);
                var field = type?.ComplexTypeGroup is { } group && term.Value is ArcFlexibleIdentifier identifier
                    ? ArcGinkgoGroupLookup.FindField(ctx, group, identifier.Name)
                    : null;
                if (field is null)
                    return Error(ctx, "Unknown field in assignment target", syntax.Expression);

                var (instance, logs) = ArcDataTypeInstance.Create(ctx, field.DataType);
                result.Logs.AddRange(logs);
                if (instance is null) return result;

                if (isFinalTerm && !term.Indices.Any())
                {
                    fieldId = field.Id;
                    targetType = instance;
                    break;
                }

                var (fieldValue, loadLogs) = ArcImplicitRegister.CreateAnonymous(ctx, instance, ArcImplicitRegisterType.LocalData);
                result.Logs.AddRange(loadLogs);
                if (fieldValue is null) return result;
                ctx.AddImplicitRegister(fieldValue);
                result.Instructions.Add(new ArcDataLoadFieldInstruction
                    { Src = assignmentTarget.Id, Dest = fieldValue.Id, FieldId = field.Id });
                assignmentTarget = fieldValue;
                targetType = instance;
            }

            if (term.Indices.Any())
            {
                if (!GenerateAssignmentIndices(ref ctx, result, term, assignmentTarget,
                        isFinalTerm, out arrayTarget, out arrayIndex, out targetType,
                        out var indexedValue))
                    return result;
                if (indexedValue is not null)
                    assignmentTarget = indexedValue;
            }
        }

        if (fieldId.HasValue && targetType.Mutability == ArcMutability.Constant)
            return Error(ctx, "Cannot assign to a constant field", syntax.Expression);
        if (arrayTarget is not null && targetType.Mutability == ArcMutability.Constant)
            return Error(ctx, "Cannot assign to an element of a constant array", syntax.Expression);
        
        ArcRelocationLabel? end = null;
        if (syntax.AssignIfNull)
        {
            var condition = assignmentTarget.Id;
            if (fieldId.HasValue)
            {
                var (current, logs) = ArcImplicitRegister.CreateAnonymous(ctx, targetType, ArcImplicitRegisterType.LocalData);
                result.Logs.AddRange(logs);
                if (current is null) return result;
                ctx.AddImplicitRegister(current);
                result.Instructions.Add(new ArcDataLoadFieldInstruction
                    { Src = assignmentTarget.Id, Dest = current.Id, FieldId = fieldId.Value });
                condition = current.Id;
            }
            else if (arrayTarget is not null && arrayIndex is not null)
            {
                var (current, logs) = ArcImplicitRegister.CreateAnonymous(ctx, targetType, ArcImplicitRegisterType.LocalData);
                result.Logs.AddRange(logs);
                if (current is null) return result;
                ctx.AddImplicitRegister(current);
                result.Instructions.Add(new ArcDataLoadArrayInstruction
                    { Array = arrayTarget.Id, Index = arrayIndex.Id, Dest = current.Id });
                condition = current.Id;
            }
            end = ArcRelocationLabel.Create();
            result.Instructions.Add(new ArcControlFlowConditionalJumpInstruction
                { Condition = condition, ConditionNotNone = true, Target = ArcRelocationTarget.ForLabel(end) });
        }

        // Evaluate the RHS only when the conditional assignment needs a value.
        var value = ArcExpressionEvaluationGenerator.Generate(ref ctx, syntax.Expression);
        result.AppendValue(value);
        
        if (result.DiscardResult || value.OutImplicitRegister is null)
        {
            return result;
        }
        
        if (targetType.Type.ActualTypeId != value.OutImplicitRegister.Instance.Type.ActualTypeId ||
            targetType.Dimension != value.OutImplicitRegister.Instance.Dimension)
        {
            return Error(ctx, "Assignment type mismatch", syntax.Expression);
        }
        
        if (arrayTarget is not null && arrayIndex is not null)
            result.Instructions.Add(new ArcDataStoreArrayInstruction
                { Src = value.OutImplicitRegister.Id, Array = arrayTarget.Id, Index = arrayIndex.Id });
        else if (fieldId.HasValue)
            result.Instructions.Add(new ArcDataStoreFieldInstruction
                { Src = value.OutImplicitRegister.Id, Dest = assignmentTarget.Id, FieldId = fieldId.Value });
        else
        {
            result.StoreOutput(assignmentTarget);
        }

        if (end is not null)
            result.Instructions.Add(new ArcControlFlowLabelInstruction { Label = end });
        
        return result;
    }

    private static bool GenerateAssignmentIndices(ref ArcFunctionGenerationContext ctx,
        ArcGinkgoInstructionGenerationResult result, ArcCallChainTerm term,
        ArcImplicitRegister array, bool deferFinalIndex, out ArcImplicitRegister? finalArray,
        out ArcImplicitRegister? finalIndex, out ArcDataTypeInstance targetType,
        out ArcImplicitRegister? indexedValue)
    {
        finalArray = null;
        finalIndex = null;
        indexedValue = null;
        targetType = array.Instance;
        var currentArray = array;
        var indices = term.Indices.ToList();
        for (var i = 0; i < indices.Count; i++)
        {
            if (currentArray.Instance.Dimension == 0)
            {
                result.AppendInstructions(ArcGinkgoInstructionGenerationResult.WithLog(LogLevel.Error, 0,
                    "Cannot index a scalar value", ctx.UnitName, term));
                return false;
            }

            var indexResult = ArcExpressionEvaluationGenerator.Generate(ref ctx, indices[i]);
            result.AppendInstructions(indexResult);
            if (result.DiscardResult || indexResult.OutImplicitRegister is not { } index)
                return false;
            if (index.Instance.Dimension != 0 || index.Instance.Type.ShortName != "int")
            {
                result.AppendInstructions(ArcGinkgoInstructionGenerationResult.WithLog(LogLevel.Error, 0,
                    "Array index must be a scalar integer", ctx.UnitName, indices[i]));
                return false;
            }

            targetType = new ArcDataTypeInstance
            {
                Type = currentArray.Instance.Type,
                Dimension = checked((ushort)(currentArray.Instance.Dimension - 1)),
                AllowNone = currentArray.Instance.AllowNone,
                Mutability = currentArray.Instance.Mutability,
            };
            if (deferFinalIndex && i == indices.Count - 1)
            {
                finalArray = currentArray;
                finalIndex = index;
                continue;
            }

            var element = new ArcImplicitRegister(ctx.NextImplicitRegisterId, targetType,
                ArcImplicitRegisterType.LocalData);
            ctx.AddImplicitRegister(element);
            result.Instructions.Add(new ArcDataLoadArrayInstruction
                { Array = currentArray.Id, Index = index.Id, Dest = element.Id });
            currentArray = element;
            indexedValue = element;
        }
        return true;
    }

    public static ArcGinkgoInstructionGenerationResult GenerateTargetLocator(
        ref ArcFunctionGenerationContext ctx, ArcCallChain syntax)
        => ArcCallChainGenerator.Generate(ref ctx, syntax);

    private static ArcGinkgoInstructionGenerationResult Error(ArcFunctionGenerationContext ctx, string message, IArcTraceable<ParserRuleContext> part)
        => ArcGinkgoInstructionGenerationResult.WithLog(LogLevel.Error, 0, message, ctx.UnitName, part);
}
