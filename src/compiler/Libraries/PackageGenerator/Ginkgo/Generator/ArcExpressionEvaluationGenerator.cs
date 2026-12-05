using System.Diagnostics;
using Arc.Compiler.PackageGenerator.Ginkgo.Instruction;
using Arc.Compiler.PackageGenerator.Ginkgo.Metadata.Data;
using Arc.Compiler.PackageGenerator.Ginkgo.Transformation;
using Arc.Compiler.PackageGenerator.Common.Models.Logging;
using Arc.Compiler.SyntaxAnalyzer.Models.Components;
using Arc.Compiler.SyntaxAnalyzer.Models.Components.CallChain;
using Arc.Compiler.SyntaxAnalyzer.Models.Data;
using Arc.Compiler.SyntaxAnalyzer.Models.Expression;
using Arc.Compiler.SyntaxAnalyzer.Models.Data.DataType;
using Arc.Compiler.SyntaxAnalyzer.Models.Data.Instant;
using Arc.Compiler.PackageGenerator.Ginkgo.Scope;
using Microsoft.Extensions.Logging;
using ArcComparisonLessThanInstruction = Arc.Compiler.PackageGenerator.Ginkgo.Instruction.ArcComparisonLessThanInstruction;
using ArcLogicalAndInstruction = Arc.Compiler.PackageGenerator.Ginkgo.Instruction.ArcLogicalAndInstruction;
using ArcLogicalNotInstruction = Arc.Compiler.PackageGenerator.Ginkgo.Instruction.ArcLogicalNotInstruction;
using ArcLogicalOrInstruction = Arc.Compiler.PackageGenerator.Ginkgo.Instruction.ArcLogicalOrInstruction;

namespace Arc.Compiler.PackageGenerator.Ginkgo.Generator;

public static class ArcExpressionEvaluationGenerator
{
    public static ArcGinkgoInstructionGenerationResult Generate(
        ref ArcFunctionGenerationContext ctx,
        ArcExpression syntax,
        ArcDataDeclarator? topLevelTarget = null)
    {
        var result = GenerateCore(ref ctx, syntax);
        if (result.DiscardResult) return result;
        if (result.OutImplicitRegister is null)
        {
            result.AppendInstructions(ArcGinkgoInstructionGenerationResult.WithLog(LogLevel.Error, 0,
                "Expression does not produce a Ginkgo value", ctx.UnitName, syntax));
            return result;
        }
        
        if (topLevelTarget is null)
        {
            return result;
        }
        
        var source = result.OutImplicitRegister;
        var (target, logs) = topLevelTarget.DataType.Value is ArcPrimitiveDataType.Infer
            ? (new ArcImplicitRegister(ctx.NextImplicitRegisterId, topLevelTarget.Identifier.Name,
                new ArcDataTypeInstance { Type = source.Instance.Type, Dimension = source.Instance.Dimension,
                    AllowNone = source.Instance.AllowNone, Mutability = topLevelTarget.Mutability },
                ArcImplicitRegisterType.LocalData), Enumerable.Empty<ArcCompilationLogBase>())
            : ArcImplicitRegister.Create(ctx, topLevelTarget, ArcImplicitRegisterType.LocalData);
        result.Logs.AddRange(logs);
        
        if (target is null)
        {
            return result;
        }
        
        if (target.Instance.Type.ActualTypeId != source.Instance.Type.ActualTypeId ||
            target.Instance.Dimension != source.Instance.Dimension)
        {
            result.AppendInstructions(ArcGinkgoInstructionGenerationResult.WithLog(LogLevel.Error, 0,
                "Initializer type does not match declaration", ctx.UnitName, syntax));
            return result;
        }
        
        ctx.AddImplicitRegister(target);
        result.StoreOutput(target);
        return result;
    }

    private static ArcGinkgoInstructionGenerationResult GenerateCore(
        ref ArcFunctionGenerationContext ctx,
        ArcExpression syntax,
        ArcDataDeclarator? topLevelTarget = null)
    {
        return syntax.Shape switch
        {
            ArcValueExpression value => GenerateDataValue(ref ctx, value.Value, topLevelTarget),
            ArcUnaryExpression unary => GenerateUnaryOperation(ref ctx, syntax, unary, topLevelTarget),
            ArcBinaryExpression binary => GenerateBinaryOperation(ref ctx, syntax, binary, topLevelTarget),
            ArcWrappedExpression wrapped => Generate(ref ctx, wrapped.Expression, topLevelTarget),
            null => throw new InvalidOperationException("Uninitialized expression shape"),
        };
    }

    private static ArcGinkgoInstructionGenerationResult GenerateDataValue(
        ref ArcFunctionGenerationContext ctx,
        ArcDataValue syntax,
        ArcDataDeclarator? topLevelTarget = null)
        => syntax switch
        {
            ArcCallChain chain => ArcCallChainGenerator.Generate(ref ctx, chain),
            ArcInstantValue instant => GenerateLiteral(ref ctx, instant),
            ArcEmptyDataValue => GenerateLiteral(ref ctx, new ArcNoneValue()),
            ArcDataType or ArcEnumAccessor or ArcLambdaExpression =>
                ArcGinkgoInstructionGenerationResult.WithLog(LogLevel.Error, 0,
                    $"Ginkgo cannot generate data value {syntax} yet", ctx.UnitName),
            null => throw new InvalidOperationException("Uninitialized data value"),
        };

    private static ArcGinkgoInstructionGenerationResult GenerateLiteral(
        ref ArcFunctionGenerationContext ctx, ArcInstantValue value)
    {
        var typeName = value.TypeName;
        
        var type = ctx.GlobalContext.ScopeTree.GetNodes<ArcScopeTreeDataTypeNode>()
            .FirstOrDefault(t => t.ShortName == typeName);
        if (type is null)
        {
            return ArcGinkgoInstructionGenerationResult.WithLog(LogLevel.Error, 0,
                $"Builtin type {typeName} is missing from the Ginkgo scope", ctx.UnitName);
        }
        
        var (output, logs) = ArcImplicitRegister.CreateAnonymous(ctx,
            new ArcDataTypeInstance { Type = type, Mutability = ArcMutability.Constant,
                AllowNone = typeName == "none" }, ArcImplicitRegisterType.LocalData);
        if (output is null) return ArcGinkgoInstructionGenerationResult.WithLogs(logs);
        ctx.AddImplicitRegister(output);
        var index = ctx.GlobalContext.InternConstant(type.ActualTypeId, value.GetRawValue());
        var instruction = new ArcDataLoadInstruction { TableIndex = index, Dest = output.Id };
        
        var result = new ArcGinkgoInstructionGenerationResult { Instructions = [instruction] };
        result.SetOutput(output);
        return result;
    }

    private static ArcGinkgoInstructionGenerationResult GenerateBinaryOperation(
        ref ArcFunctionGenerationContext ctx,
        ArcExpression syntax,
        ArcBinaryExpression operation,
        ArcDataDeclarator? topLevelTarget = null)
    {
        var result = new ArcGinkgoInstructionGenerationResult();
        var lhs = operation.Left;
        var lhsResult = Generate(ref ctx, lhs);
        result.AppendInstructions(lhsResult);
        if (result.DiscardResult || lhsResult.OutImplicitRegister is null)
        {
            return result;
        }
        
        
        var rhs = operation.Right;
        var rhsResult = Generate(ref ctx, rhs);
        result.AppendInstructions(rhsResult);
        if (result.DiscardResult || rhsResult.OutImplicitRegister is null)
        {
            return result;
        }

        var leftType = lhsResult.OutImplicitRegister.Instance;
        var rightType = rhsResult.OutImplicitRegister.Instance;
        if (leftType.Type.ActualTypeId != rightType.Type.ActualTypeId || leftType.Dimension != rightType.Dimension)
        {
            return ArcGinkgoInstructionGenerationResult.WithLog(LogLevel.Error, 0,
                "Binary operands must have matching types", ctx.UnitName, syntax);
        }
        if ((operation.Operator is ArcOperator.LogicalAnd or ArcOperator.LogicalOr) &&
            (leftType.Type.ShortName != "bool" || leftType.Dimension != 0))
        {
            return ArcGinkgoInstructionGenerationResult.WithLog(LogLevel.Error, 0,
                "Logical operands must be scalar bool values", ctx.UnitName, syntax);
        }
        
        var (outObj, outLogs) = topLevelTarget is null
            ? ArcImplicitRegister.CreateAnonymous(ctx, lhsResult.OutImplicitRegister.Instance, ArcImplicitRegisterType.LocalData)
            : ArcImplicitRegister.Create(ctx, topLevelTarget, ArcImplicitRegisterType.LocalData);

        if (outObj is null)
        {
            result.Logs.AddRange(outLogs);
            return result;
        }

        if (operation.Operator.IsComparison() || operation.Operator is
                ArcOperator.LogicalAnd or ArcOperator.LogicalOr)
        {
            var boolean = ctx.GlobalContext.ScopeTree.GetNodes<ArcScopeTreeDataTypeNode>()
                .FirstOrDefault(t => t.ShortName == "bool");
            if (boolean is null)
                return ArcGinkgoInstructionGenerationResult.WithLog(LogLevel.Error, 0, "Missing bool type", ctx.UnitName);
            outObj.Instance = new ArcDataTypeInstance { Type = boolean, Mutability = ArcMutability.Constant };
        }
        ctx.AddImplicitRegister(outObj);
        result.SetOutput(outObj);

        var instruction = CreateBinaryInstruction(operation.Operator,
            lhsResult.OutImplicitRegister.Id, rhsResult.OutImplicitRegister.Id, outObj.Id);
        if (instruction is null)
            result.Logs.Add(new ArcSourceLocatableLog(LogLevel.Critical, 0,
                "Unreachable compiler branch in processing binary expression", ctx.UnitName, syntax.Context));
        else
            result.Instructions.Add(instruction);
        
        return result;
    }

    private static ArcGinkgoInstructionBase? CreateBinaryInstruction(ArcOperator operation,
        ushort left, ushort right, ushort destination) => operation switch
    {
        ArcOperator.Plus => new ArcArithmeticAddInstruction { SrcA = left, SrcB = right, Dest = destination },
        ArcOperator.Minus => new ArcArithmeticSubtractInstruction { SrcA = left, SrcB = right, Dest = destination },
        ArcOperator.Multiply => new ArcArithmeticMultiplyInstruction { SrcA = left, SrcB = right, Dest = destination },
        ArcOperator.Divide => new ArcArithmeticDivideInstruction { SrcA = left, SrcB = right, Dest = destination },
        ArcOperator.Modulus => new ArcArithmeticModuloInstruction { SrcA = left, SrcB = right, Dest = destination },
        ArcOperator.BitwiseAnd => new ArcArithmeticBitwiseAndInstruction { SrcA = left, SrcB = right, Dest = destination },
        ArcOperator.BitwiseOr => new ArcArithmeticBitwiseOrInstruction { SrcA = left, SrcB = right, Dest = destination },
        ArcOperator.BitwiseXor => new ArcArithmeticBitwiseXorInstruction { SrcA = left, SrcB = right, Dest = destination },
        ArcOperator.LogicalAnd => new ArcLogicalAndInstruction { SrcA = left, SrcB = right, Dest = destination },
        ArcOperator.LogicalOr => new ArcLogicalOrInstruction { SrcA = left, SrcB = right, Dest = destination },
        ArcOperator.ObjectEquals or ArcOperator.ReferenceEquals => new ArcComparisonEqualInstruction
        {
            SrcL = left, SrcR = right, Dest = destination,
            CompareReference = operation == ArcOperator.ReferenceEquals,
        },
        ArcOperator.ObjectNotEquals or ArcOperator.ReferenceNotEquals => new ArcComparisonNotEqualInstruction
        {
            SrcL = left, SrcR = right, Dest = destination,
            CompareReference = operation == ArcOperator.ReferenceNotEquals,
        },
        ArcOperator.LessThan => new ArcComparisonLessThanInstruction { SrcL = left, SrcR = right, Dest = destination },
        ArcOperator.LessThanOrEqual => new ArcComparisonLessThanOrEqualInstruction { SrcL = left, SrcR = right, Dest = destination },
        ArcOperator.GreaterThan => new ArcComparisonGreaterThanInstruction { SrcL = left, SrcR = right, Dest = destination },
        ArcOperator.GreaterThanOrEqual => new ArcComparisonGreaterThanOrEqualInstruction { SrcL = left, SrcR = right, Dest = destination },
        ArcOperator.ShiftLeft => new ArcArithmeticLeftShiftInstruction { Src = left, Amount = right, Dest = destination },
        ArcOperator.ShiftRight => new ArcArithmeticRightShiftInstruction { Src = left, Amount = right, Dest = destination },
        _ => null,
    };

    private static ArcGinkgoInstructionGenerationResult GenerateUnaryOperation(
        ref ArcFunctionGenerationContext ctx,
        ArcExpression syntax,
        ArcUnaryExpression operation,
        ArcDataDeclarator? topLevelTarget = null)
    {
        var result = new ArcGinkgoInstructionGenerationResult();
        
        var src = operation.Operand;
        var srcResult = Generate(ref ctx, src);
        result.AppendInstructions(srcResult);
        if (result.DiscardResult || srcResult.OutImplicitRegister is null) return result;
        if (operation.Operator == ArcOperator.LogicalNot &&
            (srcResult.OutImplicitRegister.Instance.Type.ShortName != "bool" ||
             srcResult.OutImplicitRegister.Instance.Dimension != 0))
            return ArcGinkgoInstructionGenerationResult.WithLog(LogLevel.Error, 0,
                "Logical operand must be a scalar bool", ctx.UnitName, syntax);
        
        var (outObj, outLogs) = topLevelTarget is null
            ? ArcImplicitRegister.CreateAnonymous(ctx, srcResult.OutImplicitRegister.Instance, ArcImplicitRegisterType.LocalData)
            : ArcImplicitRegister.Create(ctx, topLevelTarget, ArcImplicitRegisterType.LocalData);
        
        if (outObj is null)
        {
            result.Logs.AddRange(outLogs);
            return result;
        }
        
        ctx.AddImplicitRegister(outObj);
        result.SetOutput(outObj);
        
        switch (operation.Operator)
        {
            case ArcOperator.BitwiseNot:
                result.Instructions.Add(new ArcArithmeticBitwiseNotInstruction
                {
                    Src = srcResult.OutImplicitRegister.Id,
                    Dest = outObj.Id,
                });
                break;
            case ArcOperator.LogicalNot:
                result.Instructions.Add(new ArcLogicalNotInstruction
                {
                    Src = srcResult.OutImplicitRegister.Id,
                    Dest = outObj.Id,
                });
                break;
            default:
                result.Logs.Add(new ArcSourceLocatableLog(LogLevel.Critical, 0, "Unreachable compiler branch in processing unary expression", ctx.UnitName, syntax.Context));
                break;
        }
        
        return result;
    }
}
