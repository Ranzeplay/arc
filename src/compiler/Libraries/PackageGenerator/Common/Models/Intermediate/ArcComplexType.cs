using Arc.Compiler.PackageGenerator.Common.Base;
using Arc.Compiler.PackageGenerator.Common.Models.Scope;

namespace Arc.Compiler.PackageGenerator.Common.Models.Intermediate
{
    internal class ArcComplexType(ArcScopeTreeGroupNode groupDescriptor) : ArcTypeBase(groupDescriptor.Name)
    {
        public ulong GroupId { get; set; } = groupDescriptor.Id;
    }
}
