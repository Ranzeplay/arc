using Arc.Compiler.PackageGenerator.Common.Interfaces;

namespace Arc.Compiler.PackageGenerator.Common.Models.Generation
{
    internal class ArcCallChainSingleTermGenerationResult
    {
        public IArcDataTypeProxy ResultDataType { get; }

        public bool IsMutable { get; }

        public bool IsArray { get; }

        public bool HasNextTerm { get; }
    }
}
