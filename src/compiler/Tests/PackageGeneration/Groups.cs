using Arc.Compiler.PackageGenerator;
using Arc.Compiler.PackageGenerator.Common.Models.Descriptors;
using Arc.Compiler.SyntaxAnalyzer;
using Arc.Compiler.SyntaxAnalyzer.Models;
using Microsoft.Extensions.Logging;

namespace Arc.Compiler.Tests.PackageGeneration
{
    [Category("PackageGeneration")]
    [CancelAfter(1000)]
    internal class Groups
    {
        private readonly ILogger _logger = LoggerFactory.Create(_ => { }).CreateLogger<Groups>();

        [TestCase("call item.update(42);")]
        [TestCase("call [Test::Item].update(item, 42);")]
        public void InstanceCallsSupportBothReceiverForms(string call)
        {
            var syntax = new ArcCompilationUnit(AntlrAdapter.ParseCompilationUnit($$"""
                namespace Test {
                    public group Item {
                        public field var count: int;
                        public func update(var self: Item, const value: int): none { self.count = value; }
                    }
                    public func main(): none { var item: Item; {{call}} }
                }
                """, _logger), _logger, "receiver-test");
            var context = ArcCombinedUnitGenerator.GenerateUnits([syntax],
                ArcPackageDescriptor.Default(ArcPackageType.Library));
            Assert.That(context.DumpFullByteStream(), Is.Not.Empty);
        }

        [Test]
        public void TestAssignment()
        {
            const string text = """
                                link Arc::Std::Compilation;
                                namespace Arc::Program {
                                	public group Foo {
                                		@Getter
                                		public field var fitem: int;
                                	}

                                	public group Bar {
                                		@Getter
                                		public field var bitem: int;

                                		public func getFoo(var self: Bar, var addend: int): Foo
                                		{
                                			var foo: Foo;
                                			foo.fitem = self.bitem + addend;

                                			return foo;
                                		}
                                	}

                                	@Export
                                	@Entrypoint
                                	public func main(var args: string[]): int {
                                		var a: Bar;
                                		a.bitem = 42;

                                		var b: Foo;
                                		b = a.getFoo(37413);

                                		return 0;
                                	}
                                }
                                """;
            
            var compilationUnit = AntlrAdapter.ParseCompilationUnit(text, _logger);
            var syntaxUnit = new ArcCompilationUnit(compilationUnit, _logger, "test");
            var context = ArcCombinedUnitGenerator.GenerateUnits([syntaxUnit], ArcPackageDescriptor.Default(ArcPackageType.Library));
            context.SetEntrypointFunctionId();
            var outputStream = context.DumpFullByteStream();
            Assert.That(outputStream, Is.Not.Null);
        }

        [Test]
        public void TestLifecycleFunctions()
        {
	        const string text = """
	                            link Arc::Std::Compilation;
	                            namespace Arc::Program {
	                            	public group Foo {
	                                    public constructor(var self: Foo): Foo { return self; }
	                            	}

	                            	@Export
	                            	@Entrypoint
	                            	public func main(var args: string[]): int {
	                            		var b: Foo;
	                            		b = new Foo();

	                            		return 0;
	                            	}
	                            }
	                            """;
            
	        var compilationUnit = AntlrAdapter.ParseCompilationUnit(text, _logger);
	        var syntaxUnit = new ArcCompilationUnit(compilationUnit, _logger, "test");
	        var context = ArcCombinedUnitGenerator.GenerateUnits([syntaxUnit], ArcPackageDescriptor.Default(ArcPackageType.Library));
	        context.SetEntrypointFunctionId();
	        var outputStream = context.DumpFullByteStream();
	        Assert.That(outputStream, Is.Not.Null);
        }
    }
}
