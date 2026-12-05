using Arc.Compiler.PackageGenerator.Acorn.Encoders;
using Arc.Compiler.PackageGenerator.Acorn.Helpers;
using Arc.Compiler.PackageGenerator.Common.Helpers;
using Arc.Compiler.PackageGenerator.Common.Interfaces;
using Arc.Compiler.PackageGenerator.Common.Models;
using Arc.Compiler.PackageGenerator.Common.Models.DebuggingInformation;
using Arc.Compiler.PackageGenerator.Common.Models.Descriptors;
using Arc.Compiler.PackageGenerator.Common.Models.Generation;
using Arc.Compiler.PackageGenerator.Common.Models.Logging;
using Arc.Compiler.PackageGenerator.Common.Models.Relocation;
using Arc.Compiler.PackageGenerator.Common.Models.Scope;
using Arc.Compiler.SyntaxAnalyzer.Interfaces;
using Microsoft.Extensions.Logging;
using System.Diagnostics;

namespace Arc.Compiler.PackageGenerator.Acorn.Models
{
    public class ArcGeneratorContext
    {
        public required ArcScopeTree GlobalScopeTree { get; set; }

        public List<byte> GeneratedData { get; set; } = [];

        public List<ArcRelocationTarget> RelocationTargets { get; } = [];

        public List<ArcMaterializedRelocationTarget> MaterializedRelocationTargets { get; } = [];

        public List<ArcRelocationLabel> Labels { get; } = [];

        public required ArcPackageDescriptor PackageDescriptor { get; set; }

        public List<ArcConstant> Constants { get; } = [];

        public required ILogger Logger { get; init; }

        public List<ArcCompilationLogBase> Logs { get; set; } = [];

        public ArcPackageSourceInformation SourceInformation { get; set; } = new();

        public void TransformLabelRelocationTargets()
        {
            for (var i = 0; i < RelocationTargets.Count; i++)
            {
                var target = RelocationTargets[i];
                // Skip non-label targets
                if (target.TargetType != ArcRelocationTargetType.Label) continue;

                target.Parameter = ArcRelocationHelper.LocateLabelRelativeLocation(Labels, target.Parameter > 0, target, Math.Abs(target.Parameter));

                RelocationTargets[i] = target;
            }
        }

        public void ApplyRelocation()
        {
            foreach (var target in MaterializedRelocationTargets)
            {
                GeneratedData.ReplaceRange((int)target.Location, target.Data);
            }
        }

        public void PreApplyRelocation()
        {
            foreach (var target in RelocationTargets)
            {
                byte[] data = target.TargetType switch
                {
                    ArcRelocationTargetType.Relative => BitConverter.GetBytes(target.Parameter),
                    ArcRelocationTargetType.Absolute => BitConverter.GetBytes(target.TargetLocation),
                    ArcRelocationTargetType.Symbol => BitConverter.GetBytes(target.Symbol.Id),
                    ArcRelocationTargetType.Label => BitConverter.GetBytes(target.Parameter),
                    _ => throw new UnreachableException(),
                };
                MaterializedRelocationTargets.Add(new(target.Location, data));
            }
        }

        public void Append(ArcPartialGenerationResult result)
        {
            RelocationTargets.AddRange(result.RelocationTargets.Select(t =>
            {
                t.Location += GeneratedData.Count;
                return t;
            }));
            Labels.AddRange(result.RelocationLabels.Select(l =>
            {
                l.Location += GeneratedData.Count;
                return l;
            }));
            Constants.AddRange(result.AddedConstants);
            GeneratedData.AddRange(result.GeneratedData);
            SourceInformation.MergeMappings(result.SourceInformation);
            Logs.AddRange(result.Logs);
        }

        public void Append(ArcGeneratorContext context)
        {
            context.Labels.ForEach(l =>
            {
                l.Location += GeneratedData.Count;
                Labels.Add(l);
            });

            context.RelocationTargets.ForEach(t =>
            {
                t.Location += GeneratedData.Count;
                RelocationTargets.Add(t);
            });

            Constants.AddRange(context.Constants);
            GeneratedData.AddRange(context.GeneratedData);
            SourceInformation.MergeMappings(context.SourceInformation);
            Logs.AddRange(context.Logs);
        }

        public ArcGenerationSource GenerateSource()
        {
            return GenerateSource([], GlobalScopeTree.Root);
        }

        public ArcGenerationSource GenerateSource(
            IEnumerable<IArcLocatable> location,
            ArcScopeTreeNodeBase? node = null,
            IEnumerable<ArcScopeTreeNamespaceNode>? linkedNamespaces = null
        )
        {
            return GenerateSourceFull(location, node!, linkedNamespaces ?? []);
        }

        public ArcGenerationSource GenerateSource(
            IEnumerable<IArcLocatable> location,
            IEnumerable<ArcScopeTreeNamespaceNode>? linkedNamespaces = null,
            ArcScopeTreeNodeBase? node = null
        )
        {
            return GenerateSourceFull(location, node!, linkedNamespaces ?? []);
        }

        private ArcGenerationSource GenerateSourceFull(
            IEnumerable<IArcLocatable> location,
            ArcScopeTreeNodeBase node,
            IEnumerable<ArcScopeTreeNamespaceNode> linkedNamespaces
        )
        {
            return new()
            {
                PackageDescriptor = PackageDescriptor,
                GlobalScopeTree = GlobalScopeTree,
                ParentSignature = new ArcSignature() { Locators = [.. location] },
                CurrentNode = node,
                LinkedNamespaces = linkedNamespaces,
                Name = PackageDescriptor.Name,
            };
        }

        public IEnumerable<byte> DumpFullByteStream()
        {
            Logger.LogInformation("Dumping full byte stream for {}", PackageDescriptor.Name);

            var result = new List<byte>();

            result.AddRange([0x20, 0x24]);

            result.AddRange(ArcPackageDescriptorEncoder.Encode(this));
            result.AddRange(ArcSymbolTableEncoder.Encode(this));
            result.AddRange(ArcConstantTableEncoder.Encode(this));
            TransformLabelRelocationTargets();
            PreApplyRelocation();
            ApplyRelocation();
            result.AddRange(GeneratedData);

            Logger.LogTrace("Generated bytes: {}", BitConverter.ToString([.. GeneratedData]).Replace("-", " "));
            Logger.LogInformation("Generated {} bytes in total", GeneratedData.Count);

            return result;
        }

        public void SetEntrypointFunctionId()
        {
            if (PackageDescriptor.Type == ArcPackageType.Executable)
            {
                var targetFunction = GlobalScopeTree.FlattenedNodes
                    .OfType<ArcScopeTreeIndividualFunctionNode>()
                    .FirstOrDefault(f => f.Annotations.Any(a => a.Key.Id == 0xb11));
                if (targetFunction == null)
                {
                    Logs.Add(new ArcSourceUnlocatableLog(LogLevel.Error, 0, "No entrypoint function found", string.Empty));
                    return;
                }

                PackageDescriptor.EntrypointFunctionId = targetFunction.Id;
            }
        }

        public void UpdateSourceSymbolInformation()
        {
            var nodes = GlobalScopeTree.FlattenedNodes
                .OfType<IArcEncodableScopeTreeNode>()
                .OfType<ArcScopeTreeNodeBase>();
            foreach (var node in nodes)
            {
                SourceInformation.SymbolMapping.Add(node.Id, node.Signature);
            }
        }
    }
}
