using Arc.Compiler.PackageGenerator.Common.Models.Descriptors;
using Microsoft.Extensions.Logging;

namespace Arc.Compiler.Circle;

internal sealed record CircleCommandOptions
{
    public required string[] Inputs { get; init; }
    public required string Output { get; init; }
    public required ArcPackageType PackageType { get; init; }
    public required bool NoStd { get; init; }
    public required LogLevel LogLevel { get; init; }
    public string? SourceInfoPath { get; init; }
    public required bool DryRun { get; init; }
    public required bool Compress { get; init; }
}

internal union CircleCommand(AcornCommand, GinkgoCommand);
