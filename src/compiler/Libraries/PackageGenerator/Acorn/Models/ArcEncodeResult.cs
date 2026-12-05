using Arc.Compiler.PackageGenerator.Common.Models.Intermediate;

namespace Arc.Compiler.PackageGenerator.Acorn.Models
{
    internal class ArcEncodeResult
    {
        public IEnumerable<byte> Data { get; set; } = [];

        public IEnumerable<ArcRelocationType> RelocationTargets { get; set; } = [];
    }
}
