using Arc.Compiler.PackageGenerator.Common.Base;
using Arc.Compiler.PackageGenerator.Common.Helpers;
using Arc.Compiler.PackageGenerator.Acorn.Helpers;
using Arc.Compiler.PackageGenerator.Common.Models.Generation;
using Arc.Compiler.SyntaxAnalyzer.Models.Data.DataType;

namespace Arc.Compiler.PackageGenerator.Acorn.Models.PrimitiveInstructions
{
    internal class ArcFunctionCallInstruction(ulong functionSymbolId, uint parameterCount, IEnumerable<ArcDataType> specializedGenericTypes) : ArcPrimitiveInstructionBase
    {
        public override byte[] Opcode => [0x36];

        public ulong FunctionSymbolId { get; set; } = functionSymbolId;

        public uint ParameterCount { get; set; } = parameterCount;

        public IEnumerable<ArcDataType> SpecializedGenericTypes { get; set; } = specializedGenericTypes;

        public override ArcPartialGenerationResult Encode(ArcGenerationSource source)
        {
            var specializedGenericTypeId = SpecializedGenericTypes.Select(t => ArcDataTypeHelper.GetDataType(source, t)?.ResolvedType.TypeId ?? 0);

            return new ArcPartialGenerationResult
            {
                GeneratedData = [
                    .. Opcode, 
                    .. BitConverter.GetBytes(FunctionSymbolId), 
                    .. BitConverter.GetBytes(ParameterCount),
                    
                    .. BitConverter.GetBytes(SpecializedGenericTypes.LongCount()),
                    .. specializedGenericTypeId.SelectMany(BitConverter.GetBytes)
                ],
            };
        }
    }
}
