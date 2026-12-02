using Arc.Compiler.PackageGenerator.Common.Base;

namespace Arc.Compiler.PackageGenerator.Common.Interfaces
{
    public interface IArcDataTypeProxy
    {
        public string TypeSignature { get; }

        public string ShortName { get; }

        public ulong ProxyTypeId { get; }

        public ulong ActualTypeId { get; }

        public ArcTypeBase ResolvedType { get; }
    }
}
