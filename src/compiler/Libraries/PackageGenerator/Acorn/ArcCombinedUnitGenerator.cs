using Arc.Compiler.PackageGenerator.AnnotationProcessors;
using Arc.Compiler.PackageGenerator.Acorn.Models;
using Arc.Compiler.PackageGenerator.Acorn.Generators;
using Arc.Compiler.PackageGenerator.Acorn.Generators.Instructions;
using Arc.Compiler.PackageGenerator.Common.Models;
using Arc.Compiler.PackageGenerator.Common.Models.Builtin;
using Arc.Compiler.PackageGenerator.Common.Models.Descriptors;
using Arc.Compiler.PackageGenerator.Common.Models.Generation;
using Arc.Compiler.PackageGenerator.Common.Models.Scope;
using Arc.Compiler.PackageGenerator.StdlibSource;
using Arc.Compiler.SyntaxAnalyzer.Generated.ANTLR;
using Arc.Compiler.SyntaxAnalyzer.Models;
using System.Collections.Immutable;
using Arc.Compiler.SyntaxAnalyzer.Models.Function;
using Microsoft.Extensions.Logging;

namespace Arc.Compiler.PackageGenerator.Acorn
{
    public static class ArcCombinedUnitGenerator
    {
        public static ArcGeneratorContext GenerateUnit(ArcCompilationUnit compilationUnit,
            ArcPackageDescriptor packageDescriptor, bool withStd = true, ILogger? logger = null) => GenerateUnits(
            [compilationUnit], packageDescriptor, withStd, logger);

        public static ArcGeneratorContext GenerateUnits(IEnumerable<ArcCompilationUnit> compilationUnitsEnum,
            ArcPackageDescriptor packageDescriptor, bool withStd = true, ILogger? logger = null)
        {
            var compilationUnits = compilationUnitsEnum.ToList();

            logger ??= compilationUnits.First().Logger;

            if (withStd)
            {
                compilationUnits.AddRange(ArcStdlibLoader.LoadSyntax(logger));
            }

            var (structures, structureLogs) =
                ArcLayeredScopeTreeGenerator.GenerateUnitStructure(compilationUnits, packageDescriptor, logger);

            var result = new ArcGeneratorContext()
            {
                Logger = logger,
                GlobalScopeTree = null!,
                PackageDescriptor = packageDescriptor
            };

            result.Logs.AddRange(structureLogs);

            var globalScopeTree = structures
                .Select(s => s.ScopeTree)
                // .Append(withStd ? ArcStdlib.GetTree() : new ArcScopeTree())
                .Append(ArcPersistentData.BaseTypeScopeTree)
                .Aggregate((a, b) =>
                {
                    a.MergeRoot(b);
                    return a;
                });

            ArcPostScopeTreeGenerationProcessor.All(ref globalScopeTree);

            foreach (var structure in structures)
            {
                var unit = structure.CompilationUnit;

                var ns = unit.Namespace;
                var iterContext = new ArcGeneratorContext
                {
                    Logger = unit.Logger,
                    GlobalScopeTree = globalScopeTree,
                    PackageDescriptor = packageDescriptor
                };

                // Generate functions

                var funcs = structure.ScopeTree
                    .GetNodes<ArcScopeTreeIndividualFunctionNode>()
                    .Where(n => Equals(n.Namespace, structure.CurrentNamespace));
                foreach (var fn in funcs)
                {
                    var genSource = iterContext.GenerateSource([ns], fn, structure.LinkedNamespaces);
                    genSource.GenericTypes = fn.GenericTypes;

                    if (fn.Annotations.Keys.Any(k => k.Signature == "NArc+NCompilation+ADeclaratorOnly"))
                    {
                        fn.BlockLength = 0;
                        fn.GenerationResult = new ArcPartialGenerationResult();
                    }
                    else
                    {
                        var fnResult =
                            ArcFunctionGenerator
                                .GenerateFunction<ArcSourceCodeParser.Arc_function_blockContext,
                                    ArcScopeTreeIndividualFunctionNode, ArcNamedFunctionDeclarator>(genSource, fn,
                                    fn.SyntaxTree, true);
                        fn.BlockLength = fnResult.GeneratedData.Count;
                        fn.GenerationResult = fnResult;
                    }
                }

                var groups = structure.ScopeTree
                    .GetNodes<ArcScopeTreeGroupNode>()
                    .Where(n => Equals(n.Namespace, structure.CurrentNamespace));
                foreach (var grp in groups)
                {
                    var groupFns = grp.GetChildren<ArcScopeTreeGroupFunctionNode>();
                    foreach (var fn in groupFns)
                    {
                        var genSource = iterContext.GenerateSource([unit.Namespace], fn, structure.LinkedNamespaces);
                        genSource.GenericTypes = [..fn.GenericTypes, ..grp.GenericTypes];

                        if (fn.Annotations.Keys.Any(k => k.Signature == "NArc+NCompilation+ADeclaratorOnly"))
                        {
                            fn.BlockLength = 0;
                            fn.GenerationResult = new ArcPartialGenerationResult();
                        }
                        else
                        {
                            var fnResult =
                                ArcFunctionGenerator
                                    .GenerateFunction<ArcSourceCodeParser.Arc_group_functionContext,
                                        ArcScopeTreeGroupFunctionNode, ArcNamedFunctionDeclarator>(genSource, fn,
                                        fn.SyntaxTree);
                            fn.BlockLength = fnResult.GeneratedData.Count;
                            fn.GenerationResult = fnResult;
                        }
                    }

                    var groupLifecycleFns = grp.GetChildren<ArcScopeTreeLifecycleFunctionNode>();
                    foreach (var fn in groupLifecycleFns)
                    {
                        var genSource = iterContext.GenerateSource([unit.Namespace], fn, structure.LinkedNamespaces);
                        genSource.GenericTypes = [..fn.GenericTypes, ..grp.GenericTypes];

                        if (fn.Annotations.Keys.Any(k => k.Signature == "NArc+NCompilation+ADeclaratorOnly"))
                        {
                            fn.BlockLength = 0;
                            fn.GenerationResult = new ArcPartialGenerationResult();
                        }
                        else
                        {
                            var fnResult =
                                ArcFunctionGenerator
                                    .GenerateFunction<ArcSourceCodeParser.Arc_group_lifecycle_functionContext,
                                        ArcScopeTreeLifecycleFunctionNode, ArcFunctionMinimalDeclarator>(genSource, fn,
                                        fn.SyntaxTree, true);
                            fn.BlockLength = fnResult.GeneratedData.Count;
                            fn.GenerationResult = fnResult;
                        }
                    }
                }

                structure.ScopeTree
                    .GetNodes<ArcScopeTreeFunctionNodeBase>()
                    .Where(t => t.GenerationResult != null)
                    .ToImmutableList()
                    .ForEach(t =>
                    {
                        // Assign entrypoint location
                        t.EntrypointPos = iterContext.GeneratedData.Count + result.GeneratedData.Count;
                        // Append the generated data
                        iterContext.Append(t.GenerationResult);
                    });

                result.Append(iterContext);
            }

            result.GlobalScopeTree = globalScopeTree;
            return result;
        }
    }
}