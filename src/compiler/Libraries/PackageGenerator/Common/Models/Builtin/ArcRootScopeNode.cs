using Arc.Compiler.PackageGenerator.Common.Models.Scope;

namespace Arc.Compiler.PackageGenerator.Common.Models.Builtin
{
    public class ArcRootScopeNode : ArcScopeTreeNodeBase
    {
        public override ArcScopeTreeNodeType NodeType => ArcScopeTreeNodeType.Root;

        public override ArcScopeTreeNodeBase Parent { get => null!; set => base.Parent = value; }

        public override string SignatureAddend => "Root";

        public override string Name => SignatureAddend;
    }
}
