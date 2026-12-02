using Arc.Compiler.PackageGenerator.Common.Models.Descriptors;
using Arc.Compiler.PackageGenerator.Common.Models.Descriptors.Function;
using Arc.Compiler.PackageGenerator.Common.Models.Generation;
using Arc.Compiler.SyntaxAnalyzer.Interfaces;
using Arc.Compiler.SyntaxAnalyzer.Models.Components;
using Arc.Compiler.SyntaxAnalyzer.Models.Expression;

namespace Arc.Compiler.PackageGenerator.Ginkgo.Scope;

public abstract class ArcScopeTreeFunctionNodeBase : ArcScopeTreeNodeBase, IArcAccessible
{
    public IEnumerable<ArcParameterDescriptor> Parameters { get; set; } = [];

    public ArcDataDeclarationDescriptor ReturnValueType { get; set; }

    public Dictionary<Common.Models.Scope.ArcScopeTreeAnnotationNode, IEnumerable<ArcExpression>> Annotations { get; set; } = [];

    public ArcAccessibility Accessibility { get; set; }

    public IEnumerable<ArcScopeTreeGenericTypeNode> GenericTypes => GetChildren<ArcScopeTreeGenericTypeNode>();

    public long EntrypointPos { get; set; }

    public long BlockLength { get; set; }

    public long DataCount { get; set; }

    public IEnumerable<ArcScopeTreeLambdaNode> LambdaExpressions => GetChildren<ArcScopeTreeLambdaNode>();

    public ArcPartialGenerationResult GenerationResult { get; set; }

    public ArcParameterDescriptor? Receiver => Parameters.FirstOrDefault(p => p.IsReceiver);

    public IEnumerable<ArcParameterDescriptor> ExplicitParameters => Parameters.Where(p => !p.IsReceiver);
}
