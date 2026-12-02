using Arc.Compiler.PackageGenerator.Common.Base;
using Arc.Compiler.PackageGenerator.Common.Models.DebuggingInformation;
using Arc.Compiler.PackageGenerator.Common.Models.Intermediate;
using Arc.Compiler.PackageGenerator.Common.Models.Logging;
using Arc.Compiler.PackageGenerator.Common.Models.Relocation;
using Microsoft.Extensions.Logging;

namespace Arc.Compiler.PackageGenerator.Common.Models.Generation
{
    public class ArcPartialGenerationResult
    {
        public List<byte> GeneratedData { get; init; } = [];

        public List<ArcRelocationTarget> RelocationTargets { get; init; } = [];

        public List<ArcRelocationLabel> RelocationLabels { get; init; } = [];

        public List<ArcDataSlot> DataSlots { get; set; } = [];

        public List<ArcConstant> AddedConstants { get; } = [];

        public long TotalGeneratedDataSlotCount { get; set; }

        public List<ArcCompilationLogBase> Logs { get; init; } = [];

        public ArcPackageSourceInformation SourceInformation { get; set; } = new();

        public bool DiscardResult => Logs.Any(l => l.Level == LogLevel.Error || l.Level == LogLevel.Critical);

        public void Append(ArcPartialGenerationResult generationResult)
        {
            RelocationTargets.AddRange(generationResult.RelocationTargets.Select(r =>
            {
                if (r.TargetType == ArcRelocationTargetType.Absolute)
                {
                    r.TargetLocation += GeneratedData.Count;
                }

                r.Location += GeneratedData.Count;

                return r;
            }).ToList());
            RelocationLabels.AddRange(generationResult.RelocationLabels.Select(l =>
            {
                l.Location += GeneratedData.Count;
                return l;
            }).ToList());
            DataSlots.AddRange(generationResult.DataSlots);

            GeneratedData.AddRange(generationResult.GeneratedData);

            AddedConstants.AddRange(generationResult.AddedConstants);

            TotalGeneratedDataSlotCount += generationResult.TotalGeneratedDataSlotCount;

            Logs.AddRange(generationResult.Logs);

            SourceInformation.MergeMappings(generationResult.SourceInformation);
        }

        public static ArcPartialGenerationResult WithLogs(IEnumerable<ArcCompilationLogBase> logs)
        {
            var result = new ArcPartialGenerationResult();
            result.Logs.AddRange(logs);
            return result;
        }
    }
}
