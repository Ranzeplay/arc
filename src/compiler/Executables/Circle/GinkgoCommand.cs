using Arc.Compiler.PackageGenerator.Common.Models.Descriptors;
using Arc.Compiler.PackageGenerator.Ginkgo.Transformation;
using Arc.Compiler.SyntaxAnalyzer.Models;
using Microsoft.Extensions.Logging;
using System.Text.Json;

namespace Arc.Compiler.Circle;

internal sealed record GinkgoCommand(CircleCommandOptions Options)
{
    private static readonly JsonSerializerOptions JsonSerializerOptions = new()
    {
        WriteIndented = true,
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
    };

    public int Compile(List<ArcCompilationUnit> compilationUnits, ILogger logger)
    {
        var artifact = ArcGinkgoArtifactGenerator.Generate(compilationUnits,
            ArcPackageDescriptor.Default(Options.PackageType), !Options.NoStd, logger, Options.Compress);

        foreach (var log in artifact.Logs)
            logger.Log(log.Level, "{}", log.FormattedMessage);
        if (artifact.DiscardResult)
        {
            logger.LogError("Failed to generate Ginkgo artifact due to {} error(s)",
                artifact.Logs.Count(log => log.Level >= LogLevel.Error));
            return 1;
        }

        if (Options.DryRun)
        {
            logger.LogInformation("dry-run specified, skipping output generation");
        }
        else
        {
            File.WriteAllBytes(Options.Output, artifact.GeneratedData);
            if (Options.SourceInfoPath is not null)
            {
                var sourceInfo = JsonSerializer.Serialize(artifact.SourceInformation,
                    options: JsonSerializerOptions);
                File.WriteAllText(Options.SourceInfoPath, sourceInfo);
            }
        }

        logger.LogInformation("Generated Ginkgo binary package ({} bytes)",
            artifact.GeneratedData.Length);
        return 0;
    }
}
