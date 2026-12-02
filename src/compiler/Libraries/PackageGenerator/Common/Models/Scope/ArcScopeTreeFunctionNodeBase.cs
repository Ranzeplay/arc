using Arc.Compiler.PackageGenerator.Acorn.Generators;
using Arc.Compiler.PackageGenerator.Common.Interfaces;
using Arc.Compiler.PackageGenerator.Common.Models.Descriptors;
using Arc.Compiler.PackageGenerator.Common.Models.Descriptors.Function;
using Arc.Compiler.PackageGenerator.Common.Models.Generation;
using Arc.Compiler.PackageGenerator.Common.Models.Relocation;
using Arc.Compiler.SyntaxAnalyzer.Interfaces;
using Arc.Compiler.SyntaxAnalyzer.Models.Components;
using Arc.Compiler.SyntaxAnalyzer.Models.Expression;

namespace Arc.Compiler.PackageGenerator.Common.Models.Scope
{
    public abstract class ArcScopeTreeFunctionNodeBase : ArcScopeTreeNodeBase, IArcEncodableScopeTreeNode, IArcAccessible
    {
        public IEnumerable<ArcParameterDescriptor> Parameters { get; set; } = [];

        public ArcDataDeclarationDescriptor ReturnValueType { get; set; }

        public Dictionary<ArcScopeTreeAnnotationNode, IEnumerable<ArcExpression>> Annotations { get; set; } = [];

        public ArcAccessibility Accessibility { get; set; }

        public IEnumerable<ArcScopeTreeGenericTypeNode> GenericTypes => GetChildren<ArcScopeTreeGenericTypeNode>();

        public long EntrypointPos { get; set; }

        public long BlockLength { get; set; }

        public long DataCount { get; set; }

        public IEnumerable<ArcScopeTreeLambdaNode> LambdaExpressions => GetChildren<ArcScopeTreeLambdaNode>();

        public ArcPartialGenerationResult GenerationResult { get; set; }

        public ArcParameterDescriptor? Receiver => Parameters.FirstOrDefault(p => p.IsReceiver);

        public IEnumerable<ArcParameterDescriptor> ExplicitParameters => Parameters.Where(p => !p.IsReceiver);

        public virtual IEnumerable<byte> Encode(ArcScopeTree tree) =>
            [
                (byte)ArcSymbolType.Function,
                ..BitConverter.GetBytes(EntrypointPos),
                ..BitConverter.GetBytes(BlockLength),

                ..ReturnValueType.Encode(tree.GetNodes<ArcScopeTreeDataTypeNode>()),

                ..BitConverter.GetBytes(Parameters.LongCount()),
                ..Parameters.SelectMany(p => p.DataType.Encode(tree.GetNodes<ArcScopeTreeDataTypeNode>())),

                ..BitConverter.GetBytes(Annotations.LongCount()),
                ..Annotations.SelectMany(a => BitConverter.GetBytes(a.Key.Id)),

                ..BitConverter.GetBytes(GenericTypes.LongCount()),
                ..GenericTypes.SelectMany(g => BitConverter.GetBytes(g.Id)),

                ..BitConverter.GetBytes(DataCount)
            ];
    }
}
