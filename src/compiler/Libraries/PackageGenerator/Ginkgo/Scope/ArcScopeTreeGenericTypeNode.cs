using Arc.Compiler.PackageGenerator.Common.Base;
using Arc.Compiler.PackageGenerator.Common.Interfaces;
using Arc.Compiler.PackageGenerator.Common.Models.Builtin;

namespace Arc.Compiler.PackageGenerator.Ginkgo.Scope;

public class ArcScopeTreeGenericTypeNode : ArcScopeTreeNodeBase, IArcDataTypeProxy
{
    public override string Name => Identifier;

    public required string Identifier { get; set; }

    public override ArcScopeTreeNodeType NodeType => ArcScopeTreeNodeType.GenericType;

    public Common.Models.Scope.ArcScopeTreeDataTypeNode ConstraintType { get; set; } = ArcPersistentData.BaseTypeScopeTree.GetNodeByName<Common.Models.Scope.ArcScopeTreeDataTypeNode>("any")!;

    public override string SignatureAddend => "P" + Name;

    public string TypeSignature => Signature;

    public ulong ProxyTypeId => ConstraintType.Id;

    public ulong ActualTypeId => Id;

    public string ShortName => Identifier;

    public ArcTypeBase ResolvedType => ConstraintType.ResolvedType;
}
