using Arc.Compiler.PackageGenerator.Common.Models.Descriptors;
using Arc.Compiler.PackageGenerator.Common.Models.Scope;
using Arc.Compiler.SyntaxAnalyzer.Models.Data;

namespace Arc.Compiler.PackageGenerator.Acorn.Generators
{
    internal static class ArcDataDeclarationGenerator
    {
        public static IEnumerable<byte> Encode(this ArcDataDeclarationDescriptor decl, IEnumerable<ArcScopeTreeDataTypeNode> typeNodes)
        {
            // TODO: Use bitmask
            var dataType = typeNodes.First(x => x.Name == decl.Type.FullName);
            return [
                .. BitConverter.GetBytes(decl.Dimension),
                decl.Mutability == ArcMutability.Variable ? (byte)0x01 : (byte)0x00,
                .. BitConverter.GetBytes(dataType.Id),
            ];
        }
    }
}
