using Antlr4.Runtime;
using Arc.Compiler.PackageGenerator.Ginkgo.Instruction;
using Arc.Compiler.PackageGenerator.Ginkgo.Metadata.Data;
using Arc.Compiler.PackageGenerator.Ginkgo.Transformation;
using Arc.Compiler.SyntaxAnalyzer.Interfaces;
using Arc.Compiler.SyntaxAnalyzer.Models.Components.CallChain;
using Arc.Compiler.SyntaxAnalyzer.Models.Expression;
using Microsoft.Extensions.Logging;

namespace Arc.Compiler.PackageGenerator.Ginkgo.Generator;

internal static class ArcArrayIndexGenerator
{
    internal sealed record Result(ArcImplicitRegister Index, ArcImplicitRegister? Value,
        ArcDataTypeInstance ElementType);

    public static Result? Generate(ref ArcFunctionGenerationContext context,
        ArcGinkgoInstructionGenerationResult instructions, ArcImplicitRegister array,
        ArcExpression expression, ArcCallChainTerm term, bool loadElement)
    {
        if (array.Instance.Dimension == 0)
        {
            AddError(instructions, context, "Cannot index a scalar value", term);
            return null;
        }

        var indexResult = ArcExpressionEvaluationGenerator.Generate(ref context, expression);
        instructions.AppendInstructions(indexResult);
        if (instructions.DiscardResult || indexResult.OutImplicitRegister is not { } index)
            return null;

        if (index.Instance.Dimension != 0 || index.Instance.Type.ShortName != "int")
        {
            AddError(instructions, context, "Array index must be a scalar integer", expression);
            return null;
        }

        var elementType = new ArcDataTypeInstance
        {
            Type = array.Instance.Type,
            Dimension = checked((ushort)(array.Instance.Dimension - 1)),
            AllowNone = array.Instance.AllowNone,
            Mutability = array.Instance.Mutability,
        };

        if (!loadElement)
            return new Result(index, null, elementType);

        var value = new ArcImplicitRegister(context.NextImplicitRegisterId, elementType,
            ArcImplicitRegisterType.LocalData);
        context.AddImplicitRegister(value);
        instructions.Instructions.Add(new ArcDataLoadArrayInstruction
        {
            Array = array.Id,
            Index = index.Id,
            Dest = value.Id,
        });
        return new Result(index, value, elementType);
    }

    private static void AddError(ArcGinkgoInstructionGenerationResult instructions,
        ArcFunctionGenerationContext context, string message,
        IArcTraceable<ParserRuleContext> location)
    {
        instructions.AppendInstructions(ArcGinkgoInstructionGenerationResult.WithLog(
            LogLevel.Error, 0, message, context.UnitName, location));
    }
}
