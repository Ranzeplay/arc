using Arc.Compiler.PackageGenerator.Common.Base;
using Arc.Compiler.PackageGenerator.Common.Models.Descriptors;

namespace Arc.Compiler.PackageGenerator.Common.Models.Intermediate
{
    public class ArcDataSlot
    {
        public ArcDataDeclarationDescriptor DeclarationDescriptor { get; set; }

        public ulong SlotId { get; set; }

        public string Name { get; set; }
    }
}
