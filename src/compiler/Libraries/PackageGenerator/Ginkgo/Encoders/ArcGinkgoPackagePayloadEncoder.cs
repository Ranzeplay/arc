using System.Text;
using Arc.Compiler.PackageGenerator.Ginkgo.Scope;
using Arc.Compiler.PackageGenerator.Ginkgo.Transformation;
using Arc.Compiler.PackageGenerator.Common.Models.Descriptors;
using Arc.Compiler.PackageGenerator.Common.Models.Relocation;

namespace Arc.Compiler.PackageGenerator.Ginkgo.Encoders;

internal static class ArcGinkgoPackagePayloadEncoder
{
    private const int MaximumPayloadLength = 256 * 1024 * 1024;
    private const uint FormatVersion = 2;

    public static byte[] Encode(ArcPackageDescriptor descriptor, List<ArcScopeTreeNodeBase> symbols,
        Dictionary<uint, uint> functionUnits, IReadOnlyList<ArcGinkgoUnitGenerationContext> contexts,
        byte[] code, bool compress = false)
    {
        var symbolIndex = new GinkgoSymbolIndex(symbols);
        var payload = WritePayload(descriptor, symbols, functionUnits, contexts, code, symbolIndex);
        if (payload.Length > MaximumPayloadLength)
            throw new InvalidDataException("Ginkgo uncompressed payload exceeds 256 MiB limit");

        return ArcGinkgoPackageEncoder.Encode(payload, compress, FormatVersion);
    }

    private static byte[] WritePayload(ArcPackageDescriptor descriptor,
        IReadOnlyCollection<ArcScopeTreeNodeBase> symbols, IReadOnlyDictionary<uint, uint> functionUnits,
        IReadOnlyList<ArcGinkgoUnitGenerationContext> contexts, byte[] code, GinkgoSymbolIndex symbolIndex)
    {
        using var payload = new MemoryStream();
        using var writer = new BinaryWriter(payload, Encoding.UTF8, leaveOpen: true);

        WriteDescriptor(writer, descriptor);
        WriteSymbols(writer, symbols, functionUnits, symbolIndex);
        WriteConstantPools(writer, contexts);
        writer.Write(code);

        return payload.ToArray();
    }

    private static void WriteDescriptor(BinaryWriter writer, ArcPackageDescriptor descriptor)
    {
        writer.Write((byte)descriptor.Type);
        WriteUtf8(writer, descriptor.Name);
        writer.Write(descriptor.Version);
        writer.Write(checked((uint)descriptor.EntrypointFunctionId));
        writer.Write(descriptor.DataAlignmentLength);
        writer.Write(descriptor.RootFunctionTableEntryPos);
        writer.Write(descriptor.RootConstantTableEntryPos);
        writer.Write(descriptor.RootGroupTableEntryPos);
        writer.Write(descriptor.RegionTableEntryPos);
    }

    private static void WriteSymbols(BinaryWriter writer, IEnumerable<ArcScopeTreeNodeBase> symbols,
        IReadOnlyDictionary<uint, uint> functionUnits, GinkgoSymbolIndex symbolIndex)
    {
        var encodedSymbols = symbols.Where(symbol => IsEncodedSymbol(symbol, functionUnits)).ToList();
        writer.Write(checked((uint)encodedSymbols.Count));

        foreach (var symbol in encodedSymbols)
        {
            writer.Write(symbol.Id);
            WriteSymbol(writer, symbol, functionUnits, symbolIndex);
        }
    }

    private static bool IsEncodedSymbol(ArcScopeTreeNodeBase node,
        IReadOnlyDictionary<uint, uint> functionUnits)
        => node is ArcScopeTreeNamespaceNode or ArcScopeTreeGroupFieldNode or ArcScopeTreeDataTypeNode
            or ArcScopeTreeGroupNode or ArcScopeTreeAnnotationNode or ArcScopeTreeEnumNode
            or ArcScopeTreeEnumMemberNode or ArcScopeTreeGenericTypeNode
            || node is ArcScopeTreeFunctionNodeBase && functionUnits.ContainsKey(node.Id);

    private static void WriteSymbol(BinaryWriter writer, ArcScopeTreeNodeBase symbol,
        IReadOnlyDictionary<uint, uint> functionUnits, GinkgoSymbolIndex symbolIndex)
    {
        switch (symbol)
        {
            case ArcScopeTreeFunctionNodeBase function:
                WriteFunction(writer, function, functionUnits[function.Id], symbolIndex);
                break;
            case ArcScopeTreeGroupFieldNode field:
                writer.Write((byte)ArcSymbolType.GroupField);
                WriteDeclaration(writer, field.DataType, symbolIndex);
                break;
            case ArcScopeTreeDataTypeNode type:
                writer.Write((byte)ArcSymbolType.DataType);
                writer.Write((byte)(type.IsInternal ? 0 : 1));
                if (!type.IsInternal)
                    writer.Write(type.ComplexTypeGroup?.Id ?? type.EnumType!.Id);
                break;
            case ArcScopeTreeGroupNode group:
                WriteGroup(writer, group, functionUnits, symbolIndex);
                break;
            case ArcScopeTreeNamespaceNode:
                writer.Write((byte)ArcSymbolType.Namespace);
                break;
            case ArcScopeTreeAnnotationNode annotation:
                writer.Write((byte)ArcSymbolType.Annotation);
                writer.Write(annotation.TargetGroup.Id);
                break;
            case ArcScopeTreeEnumNode enumeration:
                writer.Write((byte)ArcSymbolType.Enum);
                WriteIds(writer, enumeration.Annotations.Keys.Select(a => symbolIndex.AnnotationId(a.Signature)));
                WriteIds(writer, enumeration.Members.Select(member => member.Id));
                break;
            case ArcScopeTreeEnumMemberNode member:
                writer.Write((byte)ArcSymbolType.EnumMember);
                WriteIds(writer, member.Annotations.Keys.Select(a => symbolIndex.AnnotationId(a.Signature)));
                break;
            case ArcScopeTreeGenericTypeNode generic:
                writer.Write((byte)ArcSymbolType.GenericTypeParameter);
                writer.Write(symbolIndex.TypeId(generic.ConstraintType.Signature));
                break;
            default:
                throw new InvalidOperationException($"Unsupported Ginkgo symbol: {symbol.NodeType}");
        }
    }

    private static void WriteFunction(BinaryWriter writer, ArcScopeTreeFunctionNodeBase function,
        uint unitIndex, GinkgoSymbolIndex symbolIndex)
    {
        writer.Write((byte)ArcSymbolType.Function);
        writer.Write(function.EntrypointPos);
        writer.Write(function.BlockLength);
        WriteDeclaration(writer, function.ReturnValueType, symbolIndex);
        WriteCount(writer, function.Parameters.Count());
        foreach (var parameter in function.Parameters)
            WriteDeclaration(writer, parameter.DataType, symbolIndex);
        WriteIds(writer, function.Annotations.Keys.Select(a => symbolIndex.AnnotationId(a.Signature)));
        WriteIds(writer, function.GenericTypes.Select(generic => generic.Id));
        writer.Write(function.DataCount);
        writer.Write(unitIndex);
    }

    private static void WriteGroup(BinaryWriter writer, ArcScopeTreeGroupNode group,
        IReadOnlyDictionary<uint, uint> functionUnits, GinkgoSymbolIndex symbolIndex)
    {
        writer.Write((byte)ArcSymbolType.Group);
        WriteIds(writer, group.Fields.Select(field => field.Id));

        var lifecycleFunctions = group.LifecycleFunctions
            .Where(function => functionUnits.ContainsKey(function.Id)).ToList();
        WriteCount(writer, lifecycleFunctions.Count);
        foreach (var function in lifecycleFunctions)
        {
            writer.Write((byte)function.SyntaxTree.LifecycleStage);
            writer.Write(function.Id);
        }

        WriteIds(writer, group.Functions.Where(function => functionUnits.ContainsKey(function.Id))
            .Select(function => function.Id));
        WriteIds(writer, group.Groups.Select(child => child.Id));
        WriteIds(writer, group.Annotations.Keys.Select(annotation => annotation.Id));
        WriteIds(writer, group.GenericTypes.Select(generic => generic.Id));
        WriteIds(writer, group.Derivations.Select(derivation =>
            symbolIndex.TypeId(derivation.Target.TypeSignature)));
    }

    private static void WriteConstantPools(BinaryWriter writer,
        IReadOnlyList<ArcGinkgoUnitGenerationContext> contexts)
    {
        WriteCount(writer, contexts.Count);
        foreach (var context in contexts)
        {
            WriteCount(writer, context.Constants.Count);
            for (var index = 0; index < context.Constants.Count; index++)
            {
                var constant = context.Constants[index];
                writer.Write((uint)index);
                writer.Write(checked((uint)constant.TypeId));
                writer.Write(false); // Ginkgo currently encodes scalar constants only.
                var data = EncodeConstant(constant.Value);
                WriteCount64(writer, data.LongLength);
                writer.Write(data);
            }
        }
    }

    private static byte[] EncodeConstant(object value) => value switch
    {
        long integer => BitConverter.GetBytes(integer),
        decimal number => BitConverter.GetBytes((double)number),
        bool boolean => [boolean ? (byte)1 : (byte)0],
        string text => Encoding.UTF8.GetBytes(text),
        byte[] bytes => bytes,
        _ => throw new InvalidOperationException("Unsupported Ginkgo constant type")
    };

    private static void WriteDeclaration(BinaryWriter writer, ArcDataDeclarationDescriptor declaration,
        GinkgoSymbolIndex symbolIndex)
    {
        writer.Write(declaration.Dimension);
        writer.Write((byte)declaration.Mutability);
        writer.Write(symbolIndex.TypeId(declaration.Type.TypeId));
        writer.Write(declaration.AllowNone);
    }

    private static void WriteIds(BinaryWriter writer, IEnumerable<uint> ids)
    {
        var values = ids.ToArray();
        WriteCount(writer, values.Length);
        foreach (var id in values)
            writer.Write(id);
    }

    private static void WriteUtf8(BinaryWriter writer, string value)
    {
        var bytes = Encoding.UTF8.GetBytes(value);
        WriteCount64(writer, bytes.LongLength);
        writer.Write(bytes);
    }

    private static void WriteCount(BinaryWriter writer, int count)
        => writer.Write(checked((uint)count));

    private static void WriteCount64(BinaryWriter writer, long count)
        => writer.Write(checked((ulong)count));

    private sealed class GinkgoSymbolIndex
    {
        private readonly Dictionary<string, uint> annotationIds;
        private readonly Dictionary<string, uint> typeIdsBySignature;
        private readonly Dictionary<ulong, uint> typeIdsByResolvedId;

        public GinkgoSymbolIndex(IEnumerable<ArcScopeTreeNodeBase> symbols)
        {
            var symbolList = symbols.ToList();
            annotationIds = symbolList.OfType<ArcScopeTreeAnnotationNode>()
                .GroupBy(annotation => annotation.Signature)
                .ToDictionary(group => group.Key, group => group.First().Id);
            var types = symbolList.OfType<ArcScopeTreeDataTypeNode>().ToList();
            typeIdsBySignature = types.GroupBy(type => type.Signature)
                .ToDictionary(group => group.Key, group => group.First().Id);
            typeIdsByResolvedId = types.GroupBy(type => type.ResolvedType.TypeId)
                .ToDictionary(group => group.Key, group => group.First().Id);
        }

        public uint AnnotationId(string signature) => annotationIds[signature];

        public uint TypeId(string signature) => typeIdsBySignature[signature];

        public uint TypeId(ulong resolvedTypeId) => typeIdsByResolvedId[resolvedTypeId];
    }
}
