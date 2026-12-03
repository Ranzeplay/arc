using Arc.Compiler.PackageGenerator.Acorn;
using Arc.Compiler.PackageGenerator.Common.Models.Descriptors;
using Arc.Compiler.SyntaxAnalyzer.Models;
using Microsoft.Extensions.Logging;
using System.Text.Json;

namespace Arc.Compiler.Circle;

internal sealed record AcornCommand(CircleCommandOptions Options)
{
    private static readonly JsonSerializerOptions JsonSerializerOptions = new()
    {
        WriteIndented = true,
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
    };

    public int Compile(List<ArcCompilationUnit> compilationUnits, ILogger logger)
    {
        var context = ArcCombinedUnitGenerator.GenerateUnits(compilationUnits,
            ArcPackageDescriptor.Default(Options.PackageType), !Options.NoStd);

        context.SetEntrypointFunctionId();

        foreach (var log in context.Logs)
            logger.Log(log.Level, "{}", log.FormattedMessage);

        if (context.Logs.Count != 0)
        {
            logger.LogInformation("Compilation generated with {0} info(s), {1} warning(s), {2} error(s)",
                context.Logs.Count(log => log.Level == LogLevel.Information),
                context.Logs.Count(log => log.Level == LogLevel.Warning),
                context.Logs.Count(log => log.Level == LogLevel.Error));
        }

        if (context.Logs.Any(log => log.Level >= LogLevel.Error))
        {
            logger.LogError("Failed to generate package due to {} error(s) above",
                context.Logs.Count(log => log.Level >= LogLevel.Error));
            return 1;
        }

        logger.LogInformation("Generating byte stream");
        var output = context.DumpFullByteStream();

        if (Options.DryRun)
        {
            logger.LogInformation("dry-run specified, skipping output generation");
        }
        else
        {
            File.WriteAllBytes(Options.Output, [.. output]);
            if (Options.SourceInfoPath is not null)
            {
                logger.LogInformation("Generating source information");
                context.UpdateSourceSymbolInformation();
                var sourceInfo = JsonSerializer.Serialize(context.SourceInformation,
                    options: JsonSerializerOptions);
                File.WriteAllText(Options.SourceInfoPath, sourceInfo);
            }
        }

        logger.LogInformation("Done for {}", Options.PackageType.ToString().ToLowerInvariant());
        return 0;
    }
}
