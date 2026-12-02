using Arc.Compiler.PackageGenerator.Common.Base;
using Arc.Compiler.PackageGenerator.Common.Models.Scope;

namespace Arc.Compiler.PackageGenerator.Common.Models.Intermediate
{
    public class ArcEnumType(ArcScopeTreeEnumNode enumDescriptor) : ArcTypeBase(enumDescriptor.Name)
    {
        public ulong EnumId { get; set; } = enumDescriptor.Id;
    }
}
