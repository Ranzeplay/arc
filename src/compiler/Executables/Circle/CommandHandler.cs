using Arc.Compiler.SyntaxAnalyzer;
using Arc.Compiler.SyntaxAnalyzer.Models;
using Microsoft.Extensions.Logging;
using Microsoft.Extensions.Logging.Console;

namespace Arc.Compiler.Circle;

internal static class CommandHandler
{
    private static CircleCommandOptions GetOptions(CircleCommand command) => command switch
    {
        AcornCommand acorn => acorn.Options,
        GinkgoCommand ginkgo => ginkgo.Options,
        _ => throw new InvalidOperationException("Unknown Circle command format"),
    };

    public static int HandleCommand(CircleCommand command)
    {
        var options = GetOptions(command);
        using var loggerFactory = LoggerFactory.Create(builder =>
        {
            builder.AddSimpleConsole(consoleOptions =>
            {
                consoleOptions.SingleLine = true;
                consoleOptions.IncludeScopes = false;
                consoleOptions.ColorBehavior = LoggerColorBehavior.Default;
                consoleOptions.UseUtcTimestamp = false;
            });
            builder.SetMinimumLevel(options.LogLevel);
        });
        var logger = loggerFactory.CreateLogger("Circle CLI");

        logger.LogInformation("Processing {} file(s)", options.Inputs.Length);
        logger.LogInformation("Analyzing source code structure");

        var compilationUnits = new List<ArcCompilationUnit>();
        var syntaxErrors = new List<string>();
        var inputErrors = new List<string>();
        foreach (var path in options.Inputs)
        {
            try
            {
                var syntax = AntlrAdapter.ParseCompilationUnit(File.ReadAllText(path), logger, path);
                compilationUnits.Add(new ArcCompilationUnit(syntax, logger, path));
            }
            catch (ArcSyntaxException exception)
            {
                syntaxErrors.AddRange(exception.Diagnostics);
            }
            catch (IOException exception)
            {
                inputErrors.Add($"{path}: {exception.Message}");
            }
            catch (UnauthorizedAccessException exception)
            {
                inputErrors.Add($"{path}: {exception.Message}");
            }
        }

        if (inputErrors.Count > 0)
        {
            foreach (var error in inputErrors)
                logger.LogError("{}", error);
            logger.LogError("Failed to read {} input file(s)", inputErrors.Count);
            return 1;
        }
        if (syntaxErrors.Count > 0)
        {
            foreach (var error in syntaxErrors)
                logger.LogError("{}", error);
            logger.LogError("Failed to compile due to {} syntax error(s)", syntaxErrors.Count);
            return 1;
        }

        try
        {
            logger.LogInformation("Encoding instructions");
            return command switch
            {
                GinkgoCommand ginkgo => ginkgo.Compile(compilationUnits, logger),
                AcornCommand acorn => acorn.Compile(compilationUnits, logger),
                _ => throw new InvalidOperationException("Unknown Circle command format"),
            };
        }
        catch (ArcSyntaxException exception)
        {
            foreach (var error in exception.Diagnostics)
                logger.LogError("{}", error);
            logger.LogError("Failed to compile due to {} syntax error(s)", exception.Diagnostics.Count);
            return 1;
        }
    }
}
