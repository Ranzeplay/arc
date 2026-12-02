using System.Buffers.Binary;
using Arc.Compiler.PackageGenerator.Common.Base;
using Arc.Compiler.PackageGenerator.Common.Models.Generation;
using Arc.Compiler.PackageGenerator.Common.Models.Relocation;

namespace Arc.Compiler.PackageGenerator.Ginkgo.Instruction;

public closed class ArcGinkgoInstructionBase : ArcPrimitiveInstructionBase
{
    protected static byte Flags(params bool[] flags)
    {
        byte value = 0;
        for (var i = 0; i < flags.Length; i++)
            if (flags[i]) value |= (byte)(1 << i);
        return value;
    }

    private static byte[] LittleEndian(ushort value)
    {
        var bytes = new byte[sizeof(ushort)];
        BinaryPrimitives.WriteUInt16LittleEndian(bytes, value);
        return bytes;
    }

    private static byte[] LittleEndian(uint value)
    {
        var bytes = new byte[sizeof(uint)];
        BinaryPrimitives.WriteUInt32LittleEndian(bytes, value);
        return bytes;
    }

    private static byte[] ThreeRegisters(ushort first, ushort second, ushort destination,
        bool lastUseFirst, bool lastUseSecond, bool useDestinationNext)
        => [.. LittleEndian(first), .. LittleEndian(second), .. LittleEndian(destination),
            Flags(lastUseFirst, lastUseSecond, useDestinationNext)];

    private static byte[] TwoRegisters(ushort source, ushort destination,
        bool lastUseSource, bool useDestinationNext)
        => [.. LittleEndian(source), .. LittleEndian(destination),
            Flags(lastUseSource, useDestinationNext)];

    private static byte[] ShiftRegisters(ushort source, ushort amount, ushort destination,
        bool lastUseSource, bool lastUseAmount, bool useDestinationNext)
        => [.. LittleEndian(source), .. LittleEndian(amount), .. LittleEndian(destination),
            Flags(lastUseSource, lastUseAmount, useDestinationNext)];

    private static byte[] ComparisonRegisters(ushort left, ushort right, ushort destination,
        bool lastUseLeft, bool lastUseRight, bool useDestinationNext, bool compareReference)
        => [.. LittleEndian(left), .. LittleEndian(right), .. LittleEndian(destination),
            Flags(lastUseLeft, lastUseRight, useDestinationNext, compareReference)];

    public override ArcPartialGenerationResult Encode(ArcGenerationSource source)
        => Encode();

    public ArcPartialGenerationResult Encode()
    {
        var result = new ArcPartialGenerationResult();
        byte[] operands = this switch
        {
            ArcArithmeticAddInstruction i => ThreeRegisters(i.SrcA, i.SrcB, i.Dest, i.LastUseSrcA, i.LastUseSrcB, i.UseDestNext),
            ArcArithmeticSubtractInstruction i => ThreeRegisters(i.SrcA, i.SrcB, i.Dest, i.LastUseSrcA, i.LastUseSrcB, i.UseDestNext),
            ArcArithmeticMultiplyInstruction i => ThreeRegisters(i.SrcA, i.SrcB, i.Dest, i.LastUseSrcA, i.LastUseSrcB, i.UseDestNext),
            ArcArithmeticDivideInstruction i => ThreeRegisters(i.SrcA, i.SrcB, i.Dest, i.LastUseSrcA, i.LastUseSrcB, i.UseDestNext),
            ArcArithmeticModuloInstruction i => ThreeRegisters(i.SrcA, i.SrcB, i.Dest, i.LastUseSrcA, i.LastUseSrcB, i.UseDestNext),
            ArcArithmeticBitwiseAndInstruction i => ThreeRegisters(i.SrcA, i.SrcB, i.Dest, i.LastUseSrcA, i.LastUseSrcB, i.UseDestNext),
            ArcArithmeticBitwiseOrInstruction i => ThreeRegisters(i.SrcA, i.SrcB, i.Dest, i.LastUseSrcA, i.LastUseSrcB, i.UseDestNext),
            ArcArithmeticBitwiseXorInstruction i => ThreeRegisters(i.SrcA, i.SrcB, i.Dest, i.LastUseSrcA, i.LastUseSrcB, i.UseDestNext),
            ArcLogicalAndInstruction i => ThreeRegisters(i.SrcA, i.SrcB, i.Dest, i.LastUseSrcA, i.LastUseSrcB, i.UseDestNext),
            ArcLogicalOrInstruction i => ThreeRegisters(i.SrcA, i.SrcB, i.Dest, i.LastUseSrcA, i.LastUseSrcB, i.UseDestNext),
            ArcLogicalXorInstruction i => ThreeRegisters(i.SrcA, i.SrcB, i.Dest, i.LastUseSrcA, i.LastUseSrcB, i.UseDestNext),
            ArcArithmeticInverseInstruction i => TwoRegisters(i.Src, i.Dest, i.LastUseSrc, i.UseDestNext),
            ArcArithmeticBitwiseNotInstruction i => TwoRegisters(i.Src, i.Dest, i.LastUseSrc, i.UseDestNext),
            ArcLogicalNotInstruction i => TwoRegisters(i.Src, i.Dest, i.LastUseSrc, i.UseDestNext),
            ArcDataCopyInstruction i => TwoRegisters(i.Src, i.Dest, i.LastUseSrc, i.UseDestNext),
            ArcDataCloneInstruction i => TwoRegisters(i.Src, i.Dest, i.LastUseSrc, i.UseDestNext),
            ArcDataLoadReferenceInstruction i => TwoRegisters(i.Src, i.Dest, i.LastUseSrc, i.UseDestNext),
            ArcArithmeticLeftShiftInstruction i => ShiftRegisters(i.Src, i.Amount, i.Dest, i.LastUseSrc, i.LastUseAmount, i.UseDestNext),
            ArcArithmeticRightShiftInstruction i => ShiftRegisters(i.Src, i.Amount, i.Dest, i.LastUseSrc, i.LastUseAmount, i.UseDestNext),
            ArcArithmeticRightLogicalShiftInstruction i => ShiftRegisters(i.Src, i.Amount, i.Dest, i.LastUseSrc, i.LastUseAmount, i.UseDestNext),
            ArcComparisonEqualInstruction i => ComparisonRegisters(i.SrcL, i.SrcR, i.Dest, i.LastUseSrcL, i.LastUseSrcR, i.UseDestNext, i.CompareReference),
            ArcComparisonNotEqualInstruction i => ComparisonRegisters(i.SrcL, i.SrcR, i.Dest, i.LastUseSrcL, i.LastUseSrcR, i.UseDestNext, i.CompareReference),
            ArcComparisonLessThanInstruction i => ComparisonRegisters(i.SrcL, i.SrcR, i.Dest, i.LastUseSrcL, i.LastUseSrcR, i.UseDestNext, i.CompareReference),
            ArcComparisonLessThanOrEqualInstruction i => ComparisonRegisters(i.SrcL, i.SrcR, i.Dest, i.LastUseSrcL, i.LastUseSrcR, i.UseDestNext, i.CompareReference),
            ArcComparisonGreaterThanInstruction i => ComparisonRegisters(i.SrcL, i.SrcR, i.Dest, i.LastUseSrcL, i.LastUseSrcR, i.UseDestNext, i.CompareReference),
            ArcComparisonGreaterThanOrEqualInstruction i => ComparisonRegisters(i.SrcL, i.SrcR, i.Dest, i.LastUseSrcL, i.LastUseSrcR, i.UseDestNext, i.CompareReference),
            ArcDataLoadInstruction i => [.. LittleEndian(i.TableIndex), .. LittleEndian(i.Dest), Flags(i.LoadAsReference, i.UsageHint)],
            ArcDataInitObjectInstruction i => [.. LittleEndian(i.TypeId), .. LittleEndian(i.Dest), .. LittleEndian(i.Dimension), Flags(i.UsageHint)],
            ArcDataLoadFieldInstruction i => [.. LittleEndian(i.Src), .. LittleEndian(i.Dest), .. LittleEndian(i.FieldId), Flags(i.LastUseSrc, i.UsageHint)],
            ArcDataStoreFieldInstruction i => [.. LittleEndian(i.Src), .. LittleEndian(i.Dest), .. LittleEndian(i.FieldId), Flags(i.LastUseSrc, i.UsageHint)],
            ArcDataLoadArrayInstruction i => [.. LittleEndian(i.Array), .. LittleEndian(i.Index), .. LittleEndian(i.Dest), Flags(i.LastUseArray, i.LastUseIndex, i.UsageHint)],
            ArcDataStoreArrayInstruction i => [.. LittleEndian(i.Src), .. LittleEndian(i.Array), .. LittleEndian(i.Index), Flags(i.LastUseSrc, i.LastUseArray, i.LastUseIndex)],
            ArcControlFlowBindArgInstruction i => [.. LittleEndian(i.Src), Flags(i.LastUseSrc)],
            ArcControlFlowPrepareCallInstruction i => [.. LittleEndian(i.FunctionSymbolId)],
            ArcControlFlowReturnWithValueInstruction i => [.. LittleEndian(i.Src), Flags(i.ExpectReturnValue)],
            ArcControlFlowReturnInstruction i => [Flags(i.ExpectReturnValue)],
            ArcControlFlowInvokeInstruction i => [.. LittleEndian(i.Dest), Flags(i.IsVirtual)],
            ArcControlFlowUnconditionalJumpInstruction i => [.. EncodeTarget(i.Target, 0)],
            ArcControlFlowConditionalJumpInstruction i => [
                .. LittleEndian(i.Condition),
                .. EncodeTarget(i.Target, sizeof(ushort)), Flags(i.ConditionTrue, i.ConditionFalse, i.ConditionNotNone, i.ConditionNone, i.LastUseCondition)],
            ArcNoOperationInstruction => [],
            ArcControlFlowLabelInstruction i => EncodeLabel(i),
        };
        result.GeneratedData.AddRange(Opcode);
        result.GeneratedData.AddRange(operands);
        return result;

        byte[] EncodeLabel(ArcControlFlowLabelInstruction instruction)
        {
            if (instruction.Label is { } label)
                result.RelocationLabels.Add(new ArcRelocationLabel
                {
                    Layer = label.Layer, Type = label.Type, Name = label.Name, Location = 0
                });
            return [];
        }

        byte[] EncodeTarget(ArcRelocationTarget target, int operandOffset)
        {
            var copy = new ArcRelocationTarget
            {
                TargetType = target.TargetType, Layer = target.Layer,
                Parameter = target.Parameter, Location = Opcode.Length + operandOffset
            };
            switch (target.TargetType)
            {
                case ArcRelocationTargetType.Absolute: copy.TargetLocation = target.TargetLocation; break;
                case ArcRelocationTargetType.Relative: copy.Offset = target.Offset; break;
                case ArcRelocationTargetType.Label: copy.Label = target.Label; break;
                case ArcRelocationTargetType.Symbol: copy.Symbol = target.Symbol; break;
                default: throw new ArgumentOutOfRangeException(nameof(target));
            }
            result.RelocationTargets.Add(copy);
            return new byte[sizeof(short)];
        }
    }
}
