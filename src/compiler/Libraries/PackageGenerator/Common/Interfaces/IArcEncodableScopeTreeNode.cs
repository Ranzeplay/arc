using Arc.Compiler.PackageGenerator.Common.Models.Scope;

namespace Arc.Compiler.PackageGenerator.Common.Interfaces
{
    public interface IArcEncodableScopeTreeNode
    {
        public IEnumerable<byte> Encode(ArcScopeTree tree);
    }
}
