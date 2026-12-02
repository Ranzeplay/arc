using Microsoft.Extensions.Logging;

namespace Arc.Compiler.PackageGenerator.Common.Models.Logging
{
    public abstract class ArcCompilationLogBase
    {
        public abstract LogLevel Level { get; }

        public abstract uint Code { get; }

        public abstract string FormattedMessage { get; }
    }
}
