using System.Buffers.Binary;
using Arc.Compiler.PackageGenerator.Common.Models.Generation;
using Arc.Compiler.PackageGenerator.Common.Models.Relocation;
using Arc.Compiler.PackageGenerator.Common.Models.Logging;
using Microsoft.Extensions.Logging;

namespace Arc.Compiler.PackageGenerator.Ginkgo.Transformation;

/// <summary>Validates and patches function-local jumps in encoded instruction bytes.</summary>
public static class ArcRelocationResolver
{
    public static void Resolve(ArcPartialGenerationResult result, IReadOnlySet<long> boundaries)
    {
        if (result.DiscardResult) return;
        var labels = result.RelocationLabels.GroupBy(l => (l.Layer, l.Type)).ToList();
        if (labels.Any(g => g.Count() != 1))
        {
            Fail("Duplicate Ginkgo relocation label");
            return;
        }
        var lookup = labels.ToDictionary(g => g.Key, g => g.Single().Location);
        var bytes = result.GeneratedData.ToArray();
        var instructionStarts = boundaries.Order().ToArray();
        foreach (var target in result.RelocationTargets)
        {
            long destination;
            switch (target.TargetType)
            {
                case ArcRelocationTargetType.Label:
                    if (!lookup.TryGetValue((target.Layer, target.Label), out destination))
                    {
                        Fail("Unresolved Ginkgo relocation label");
                        continue;
                    }
                    destination = checked(destination + target.Parameter);
                    break;
                case ArcRelocationTargetType.Absolute:
                    destination = checked(target.TargetLocation + target.Parameter);
                    break;
                case ArcRelocationTargetType.Relative:
                {
                    var relativeSourceStart = boundaries
                        .Where(boundary => boundary < target.Location)
                        .DefaultIfEmpty(-1)
                        .Max();
                    var relativeSourceIndex = Array.BinarySearch(instructionStarts, relativeSourceStart);
                    var nextIndex = relativeSourceIndex + 1;
                    if (relativeSourceIndex < 0 || nextIndex >= instructionStarts.Length)
                    {
                        Fail("Ginkgo relative relocation is outside its containing instruction");
                        continue;
                    }
                    destination = checked(instructionStarts[nextIndex] + target.Offset + target.Parameter);
                    break;
                }
                default:
                    Fail("Ginkgo jumps require function-local addresses, not Acorn symbols");
                    continue;
            }
            if (!boundaries.Contains(destination))
            {
                Fail("Ginkgo jump destination is not an instruction boundary in this function");
                continue;
            }
            var sourceStart = instructionStarts.LastOrDefault(boundary => boundary < target.Location);
            var sourceIndex = Array.BinarySearch(instructionStarts, sourceStart);
            var destinationIndex = Array.BinarySearch(instructionStarts, destination);
            if (sourceIndex < 0 || destinationIndex < 0)
            {
                Fail("Ginkgo jump destination is not an instruction boundary in this function");
                continue;
            }
            var relativeInstructions = destinationIndex - sourceIndex - 1;
            if (relativeInstructions is < short.MinValue or > short.MaxValue)
            {
                Fail("Ginkgo jump exceeds the signed 16-bit instruction range");
                continue;
            }
            BinaryPrimitives.WriteInt16LittleEndian(bytes.AsSpan(checked((int)target.Location), sizeof(short)),
                (short)relativeInstructions);
        }
        if (!result.DiscardResult)
        {
            result.GeneratedData.Clear();
            result.GeneratedData.AddRange(bytes);
            result.RelocationTargets.Clear();
        }

        void Fail(string message)
        {
            result.Logs.Add(new ArcSourceUnlocatableLog(LogLevel.Error, 0, message, "Ginkgo relocation resolver"));
            result.GeneratedData.Clear();
        }
    }
}
