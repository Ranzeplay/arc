using Arc.Compiler.PackageGenerator;
using Arc.Compiler.PackageGenerator.Common.Models.Descriptors;
using Arc.Compiler.SyntaxAnalyzer;
using Arc.Compiler.SyntaxAnalyzer.Models;
using Microsoft.Extensions.Logging;

namespace Arc.Compiler.Tests.PackageGeneration
{
    [Category("PackageGeneration")]
    [CancelAfter(1000)]
    internal class SingleCompilationUnit
    {
        private readonly ILogger _logger = LoggerFactory.Create(builder => { }).CreateLogger<SingleCompilationUnit>();

        private const string Text = """
                                    link Arc::Std;
                                    link Arc::Std::Compilation;
                                    
                                    namespace Arc::Program {
                                    	@Export
                                    	public group ArcExample {
                                    		@Getter
                                    		public field const foo: string;
                                    		@Accessor
                                    		public field var bar: string;
                                    
                                    		private func eval(): bool {
                                    			return false;
                                    		}
                                    
                                    		public func empty(): none {}
                                    	}
                                    
                                    	@Export
                                    	@Entrypoint
                                    	public func main(var args: string[]): none {
                                    		var a: int;
                                    		# a = [Console].readLn();
                                    		var b: int;
                                    		a = 114514;
                                    		b = 1919810;
                                    		const c: int;
                                    		if (a > b) { c = a + b; }
                                    		elif (a < b) { c = a * b; }
                                    		else { c = a - b; }
                                    
                                    		# call [Console].PrintLn("Hello, world!");
                                            
                                            call test();

                                            while (1 > 0) { a = 2233; }
                                    
                                    		return [Arc::Program].test();
                                    	}
                                        
                                        public func test(): int {
                                            return 0;
                                        }
                                    }
                                    """;

        [Test]
        public void Generation()
        {
            var compilationUnitContext = AntlrAdapter.ParseCompilationUnit(Text, _logger);
            var unit = new ArcCompilationUnit(compilationUnitContext, _logger, "test");
            var context = ArcCombinedUnitGenerator.GenerateUnits([unit], ArcPackageDescriptor.Default(ArcPackageType.Library));
            Assert.That(context.GlobalScopeTree.FlattenedNodes.Count(s => s.Namespace?.Name == "Program"), Is.EqualTo(10));
        }

        [Test]
        public void DumpTest()
        {
            var compilationUnit = AntlrAdapter.ParseCompilationUnit(Text, _logger);
            var syntaxUnit = new ArcCompilationUnit(compilationUnit, _logger, "test");
            var context = ArcCombinedUnitGenerator.GenerateUnits([syntaxUnit], ArcPackageDescriptor.Default(ArcPackageType.Executable));

            var outputStream = context.DumpFullByteStream();

            Assert.That(outputStream, Is.Not.Null);
        }

        [Test]
        public void HelloWorld()
        {
            const string text = """
                                link Arc::Std::Console;
                                link Arc::Std::Compilation;
                                
                                namespace Program
                                {
                                	@Entrypoint
                                	public func main(var args: string[]): int
                                	{
                                		call PrintString("Hello, world!\n");
                                
                                		return 0;
                                	}	
                                }
                                """;

            var compilationUnit = AntlrAdapter.ParseCompilationUnit(text, _logger);
            var syntaxUnit = new ArcCompilationUnit(compilationUnit, _logger, "test");
            var context = ArcCombinedUnitGenerator.GenerateUnits([syntaxUnit], ArcPackageDescriptor.Default(ArcPackageType.Executable));
            context.SetEntrypointFunctionId();
            var outputStream = context.DumpFullByteStream();
            Assert.That(outputStream, Is.Not.Null);
        }

        [Test]
        public void Fibonacci()
        {
            const string text = """
                                link Arc::Std::Console;
                                link Arc::Std::Compilation;

                                namespace Arc::Program {
                                	# @Export
                                	@Entrypoint
                                	public func main(var args: string[]): int {
                                		var i: int;
                                		i = 0;
                                		while (i < 40)
                                		{
                                			const value: int;
                                			value = fib(i);
                                			call PrintInteger(value);
                                			call PrintString("\n");
                                			i = i + 1;
                                		}

                                		return 0;
                                	}

                                	public func fib(const n: int): int
                                	{
                                		if (n <= 1)
                                		{
                                			return 1;
                                		}
                                		else
                                		{
                                			return fib(n - 1) + fib(n - 2);
                                		}
                                	}
                                }
                                """;

            var compilationUnit = AntlrAdapter.ParseCompilationUnit(text, _logger);
            var syntaxUnit = new ArcCompilationUnit(compilationUnit, _logger, "test");
            var context = ArcCombinedUnitGenerator.GenerateUnits([syntaxUnit], ArcPackageDescriptor.Default(ArcPackageType.Executable));
            context.SetEntrypointFunctionId();
            var outputStream = context.DumpFullByteStream();
            Assert.That(outputStream, Is.Not.Null);
        }
    }
}
