using Arc.Compiler.PackageGenerator.Common.Base;
using Arc.Compiler.SyntaxAnalyzer.Models.Components;
using Arc.Compiler.SyntaxAnalyzer.Models.Data;

namespace Arc.Compiler.PackageGenerator.Common.Models.Descriptors
{
    public class ArcDataDeclarationDescriptor
    {
        public required ArcTypeBase Type { get; set; }

        public int Dimension { get; set; }

        public bool AllowNone { get; set; }

        public ArcMutability Mutability { get; set; }

        public ArcDataDeclarator SyntaxTree { get; init; }
    }
}
