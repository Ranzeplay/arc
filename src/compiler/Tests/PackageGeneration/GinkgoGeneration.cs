using System.Buffers.Binary;
using Arc.Compiler.PackageGenerator.Ginkgo.Scope;
using Arc.Compiler.PackageGenerator.Ginkgo.Transformation;
using Arc.Compiler.PackageGenerator.Common.Models.Descriptors;
using Arc.Compiler.SyntaxAnalyzer;
using Arc.Compiler.SyntaxAnalyzer.Models;
using Microsoft.Extensions.Logging;

namespace Arc.Compiler.Tests.PackageGeneration;

public class GinkgoGeneration
{
    [Test]
    public void IndexedReadsAndWritesGenerateArrayInstructions()
    {
        var (units, logs) = GenerateSource("""
            namespace Test {
                public group Item { public field var value: int; }
                public func read(var values: int[], const index: int): int {
                    return values[index];
                }
                public func write(var values: int[], const index: int, const value: int): none {
                    values[index] = value;
                }
                public func update(var values: Item[], const index: int): none {
                    values[index].value = 7;
                }
            }
            """);
        Assert.That(logs.Where(l => l.Level >= LogLevel.Error), Is.Empty);
        var functions = units.Single().ScopeTree.GetNodes<ArcScopeTreeFunctionNodeBase>();
        Assert.That(functions.Single(f => f.Name == "read").GenerationResult.GeneratedData,
            Does.Contain((byte)0x29));
        Assert.That(functions.Single(f => f.Name == "write").GenerationResult.GeneratedData,
            Does.Contain((byte)0x2a));
        var update = functions.Single(f => f.Name == "update").GenerationResult.GeneratedData;
        Assert.That(update, Does.Contain((byte)0x29));
        Assert.That(update, Does.Contain((byte)0x28));
    }

    [Test]
    public void DerivedGroupsCanReadAndWriteInheritedFields()
    {
        var (units, logs) = GenerateSource("""
            namespace Test {
                public group Base { public field var value: int; }
                public group Derived : Base {}
                public func read(const item: Derived): int { return item.value; }
                public func write(var item: Derived, const value: int): none { item.value = value; }
            }
            """);

        Assert.That(logs.Where(log => log.Level >= LogLevel.Error), Is.Empty);
        var functions = units.Single().ScopeTree.GetNodes<ArcScopeTreeFunctionNodeBase>();
        Assert.That(functions.Single(function => function.Name == "read").GenerationResult.GeneratedData,
            Does.Contain((byte)0x27));
        Assert.That(functions.Single(function => function.Name == "write").GenerationResult.GeneratedData,
            Does.Contain((byte)0x28));
    }

    [Test]
    public void MemberAndExplicitReceiverCallsHaveIdenticalLowering()
    {
        var (units, logs) = GenerateSource("""
            namespace Test {
                public group Item {
                    public field var count: int;
                    public func update(var self: Item, const value: int): Item {
                        self.count = value;
                        return self;
                    }
                }
                public func member(): none {
                    var item: Item = new Item();
                    call item.update(42).update(item.count);
                }
                public func qualified(): none {
                    var item: Item = new Item();
                    call [Test::Item].update(item, 42).update(item.count);
                }
            }
            """);
        Assert.That(logs.Where(l => l.Level >= LogLevel.Error), Is.Empty);
        var functions = units.Single().ScopeTree.GetNodes<ArcScopeTreeFunctionNodeBase>();
        Assert.That(functions.Single(f => f.Name == "qualified").GenerationResult.GeneratedData,
            Is.EqualTo(functions.Single(f => f.Name == "member").GenerationResult.GeneratedData));
        var method = functions.Single(f => f.Name == "update");
        Assert.Multiple(() =>
        {
            Assert.That(method.Receiver, Is.SameAs(method.Parameters.First()));
            Assert.That(method.ExplicitParameters.Single().RawFullName, Is.EqualTo("value"));
        });
    }

    [TestCase("call item.update(42);", true)]
    [TestCase("call [Test::Item].update(item, 42);", true)]
    [TestCase("call [Test::Item].update(item, true);", false)]
    [TestCase("call [Test::Item].update(42, 42);", false)]
    [TestCase("call [Test::Item].update(42);", false)]
    [TestCase("call item.staticFunction();", false)]
    [TestCase("call [Test::Item].staticFunction(item);", true)]
    public void ReceiverAndExplicitArgumentsAreMatchedSeparately(string call, bool valid)
    {
        var (_, logs) = GenerateSource($$"""
            namespace Test {
                public group Item {
                    public func update(var self: Item, const value: int): none {}
                    public func staticFunction(const value: Item): none {}
                }
                public func main(): none { var item: Item = new Item(); {{call}} }
            }
            """);
        Assert.That(logs.Any(l => l.Level >= LogLevel.Error), Is.EqualTo(!valid));
    }

    [TestCase("return self;", "self is only available")]
    [TestCase("self.count = 1;", "self is only available")]
    public void ReceiverlessFunctionsCannotUseSelf(string body, string diagnostic)
    {
        var (_, logs) = Generate(body);
        Assert.That(logs.Any(l => l.Level == LogLevel.Error && l.FormattedMessage.Contains(diagnostic)), Is.True);
    }

    [TestCase("public func invalid(var self: int): none {}")]
    [TestCase("public group Item { public func invalid(var self: int): none {} }")]
    [TestCase("public group Item { public func invalid(var self: Item[]): none {} }")]
    public void InvalidReceiverDeclarationsProduceDiagnostics(string declaration)
    {
        var (_, logs) = GenerateSource($"namespace Test {{ {declaration} }}");
        Assert.That(logs.Any(l => l.Level == LogLevel.Error && l.FormattedMessage.Contains("enclosing group type")), Is.True);
    }

    [Test]
    public void ReceiverCallsCanUseSelfInNestedArguments()
    {
        var (_, logs) = GenerateSource("""
            namespace Test {
                public group Item {
                    public field var count: int;
                    public func identity(var self: Item, const value: int): int { return value; }
                    public func update(var self: Item): none {
                        self.count = self.identity([Test::Item].identity(self, self.count));
                    }
                }
            }
            """);
        Assert.That(logs.Where(l => l.Level >= LogLevel.Error), Is.Empty);
    }

    private static (IReadOnlyList<ArcGinkgoUnitGenerationContext> Units,
        IReadOnlyList<Arc.Compiler.PackageGenerator.Common.Models.Logging.ArcCompilationLogBase> Logs) Generate(string body)
        => GenerateSource($"namespace Test {{ public func main(): none {{ {body} }} }}");

    private static (IReadOnlyList<ArcGinkgoUnitGenerationContext> Units,
        IReadOnlyList<Arc.Compiler.PackageGenerator.Common.Models.Logging.ArcCompilationLogBase> Logs) GenerateSource(string text)
    {
        using var factory = LoggerFactory.Create(_ => { });
        var logger = factory.CreateLogger<GinkgoGeneration>();
        var unit = new ArcCompilationUnit(AntlrAdapter.ParseCompilationUnit(text, logger), logger, "ginkgo-test");
        return ArcGinkgoUnitGenerator.Generate([unit], ArcPackageDescriptor.Default(ArcPackageType.Library));
    }

    [TestCase("int", "return 42;", (byte)1)]
    [TestCase("none", "return;", (byte)0)]
    [TestCase("none", "", (byte)0)]
    public void ReturnsSetExpectReturnValueFromTheDeclaredType(string returnType, string body, byte expectedFlag)
    {
        var (units, logs) = GenerateSource(
            $"namespace Test {{ public func main(): {returnType} {{ {body} }} }}");
        Assert.That(logs.Any(l => l.Level is LogLevel.Error or LogLevel.Critical), Is.False);
        var function = units.Single().ScopeTree.GetNodes<ArcScopeTreeFunctionNodeBase>().Single();
        Assert.That(function.GenerationResult.GeneratedData.Last(), Is.EqualTo(expectedFlag));
    }

    [Test]
    public void NestedControlFlowResolvesBranchesAndKeepsRegistersUnique()
    {
        var (units, logs) = Generate("""
            var counter: int = 0;
            while (counter < 3) {
                if (counter == 1) { counter = counter + 1; continue; }
                counter = counter + 1;
                if (counter == 3) { break; }
            }
            """);
        Assert.That(logs.Any(l => l.Level is LogLevel.Error or LogLevel.Critical), Is.False);
        var function = units.Single().ScopeTree.GetNodes<ArcScopeTreeFunctionNodeBase>().Single();
        Assert.Multiple(() =>
        {
            Assert.That(function.GenerationResult.GeneratedData, Is.Not.Empty);
            Assert.That(function.GenerationResult.RelocationTargets, Is.Empty);
            Assert.That(function.DataCount, Is.GreaterThan(1));
        });
    }

    [Test]
    public void ABlockLocalIsNotVisibleAfterItsBlock()
    {
        var (_, logs) = Generate("if (true) { var hidden: int = 1; } hidden = 2;");
        Assert.That(logs.Any(l => l.Level == LogLevel.Error), Is.True);
    }

    [Test]
    public void InvalidLoopControlProducesADiagnostic()
    {
        var (_, logs) = Generate("break;");
        Assert.That(logs.Any(l => l.Level == LogLevel.Error), Is.True);
    }

    [Test]
    public void CallInitializerUsesTheDeclaredOutputRegisterDirectly()
    {
        var (units, logs) = GenerateSource("""
            namespace Test {
                public func answer(): int { return 42; }
                public func main(): none { var value: int = [Test].answer(); }
            }
            """);
        Assert.That(logs.Any(l => l.Level >= LogLevel.Error), Is.False);
        var function = units.Single().ScopeTree.GetNodes<ArcScopeTreeFunctionNodeBase>().Single(f => f.Name == "main");
        var bytes = function.GenerationResult.GeneratedData.ToArray();
        Assert.That(bytes.Length, Is.EqualTo(11)); // pcall, invoke, retn; no copy
        Assert.That(bytes[5], Is.EqualTo(0x19));
        Assert.That(BinaryPrimitives.ReadUInt16LittleEndian(bytes.AsSpan(6)), Is.EqualTo(1));
    }

    [Test]
    public void CallAssignmentWritesToTheExistingLocalRegister()
    {
        var (units, logs) = GenerateSource("""
            namespace Test {
                public func answer(): int { return 42; }
                public func main(): none { var value: int = 0; value = [Test].answer(); }
            }
            """);
        Assert.That(logs.Any(l => l.Level >= LogLevel.Error), Is.False);
        var function = units.Single().ScopeTree.GetNodes<ArcScopeTreeFunctionNodeBase>().Single(f => f.Name == "main");
        var bytes = function.GenerationResult.GeneratedData.ToArray();
        Assert.That(bytes.Length, Is.EqualTo(25)); // ld, copy, pcall, invoke, retn
        Assert.That(bytes[19], Is.EqualTo(0x19));
        Assert.That(BinaryPrimitives.ReadUInt16LittleEndian(bytes.AsSpan(20)),
            Is.EqualTo(BinaryPrimitives.ReadUInt16LittleEndian(bytes.AsSpan(11))));
    }

    [Test]
    public void ReturnedCallReadsTheInvokeDestination()
    {
        var (units, logs) = GenerateSource("""
            namespace Test {
                public func answer(): int { return 42; }
                public func main(): int { return [Test].answer(); }
            }
            """);
        Assert.That(logs.Any(l => l.Level >= LogLevel.Error), Is.False);
        var function = units.Single().ScopeTree.GetNodes<ArcScopeTreeFunctionNodeBase>().Single(f => f.Name == "main");
        var bytes = function.GenerationResult.GeneratedData.ToArray();
        Assert.That(bytes.Length, Is.EqualTo(13)); // pcall, invoke, retv
        Assert.That(bytes[5], Is.EqualTo(0x19));
        Assert.That(bytes[9], Is.EqualTo(0x1a));
        Assert.That(BinaryPrimitives.ReadUInt16LittleEndian(bytes.AsSpan(10)),
            Is.EqualTo(BinaryPrimitives.ReadUInt16LittleEndian(bytes.AsSpan(6))));
    }

    [Test]
    public void NestedValueCallsCanInitializeLocalsAndFeedOtherCalls()
    {
        var (_, logs) = GenerateSource("""
            namespace Test {
                public func identity(const value: int): int { return value; }
                public func main(): none {
                    var result: int = [Test].identity([Test].identity(42)) + 1;
                    call [Test].identity(result);
                }
            }
            """);
        Assert.That(logs.Any(l => l.Level is LogLevel.Error or LogLevel.Critical), Is.False);
    }

    [Test]
    public void VoidCallsCannotInitializeValueLocals()
    {
        var (_, logs) = GenerateSource("""
            namespace Test {
                public func sink(): none {}
                public func main(): none { var value: int = [Test].sink(); }
            }
            """);
        Assert.That(logs.Any(l => l.Level == LogLevel.Error), Is.True);
    }

    [Test]
    public void QualifiedCallsResolveAllOverloads()
    {
        var (_, logs) = GenerateSource("""
            namespace Test {
                public func sink(const value: int): none {}
                public func sink(const value: bool): none {}
                public func main(): none { call [Test].sink(true); }
            }
            """);
        Assert.That(logs.Any(l => l.Level is LogLevel.Error or LogLevel.Critical), Is.False);
    }

    [Test]
    public void ConstructorAndFieldAssignmentPreserveDeclaredMutability()
    {
        var (units, logs) = GenerateSource("""
            namespace Test {
                public group Item {
                    public field var count: int;
                    public constructor(var self: Item, const initial: int): none {
                        self.count = initial;
                    }
                }
                public func main(): none {
                    var item: Item = new Item(1);
                    item.count = 2;
                }
            }
            """);
        Assert.That(logs.Any(l => l.Level is LogLevel.Error or LogLevel.Critical), Is.False);
        Assert.That(units.Single().ScopeTree.GetNodes<ArcScopeTreeFunctionNodeBase>()
            .All(f => f.GenerationResult.GeneratedData.Count > 0), Is.True);
    }

    [Test]
    public void ConstantFieldsCannotBeAssigned()
    {
        var (_, logs) = GenerateSource("""
            namespace Test {
                public group Item { public field const count: int; }
                public func main(): none {
                    var item: Item = new Item();
                    item.count = 2;
                }
            }
            """);
        Assert.That(logs.Any(l => l.Level == LogLevel.Error && l.FormattedMessage.Contains("constant field")), Is.True);
    }

    [TestCase(false)]
    [TestCase(true)]
    public void ConstructionStoresTheAllocatedObjectRatherThanTheVoidCallResult(bool explicitConstructor)
    {
        var constructor = explicitConstructor ? "public constructor(var self: Item): none {}" : "";
        var (units, logs) = GenerateSource($$"""
            namespace Test {
                public group Item { {{constructor}} }
                public func main(): none { var item: Item = new Item(); }
            }
            """);
        Assert.That(logs.Any(l => l.Level >= LogLevel.Error), Is.False);
        var function = units.Single().ScopeTree.GetNodes<ArcScopeTreeFunctionNodeBase>().Single(f => f.Name == "main");
        var bytes = function.GenerationResult.GeneratedData.ToArray();
        var copyOffset = explicitConstructor ? 23 : 10;
        Assert.That(bytes.Length, Is.EqualTo(copyOffset + 8)); // copy and retn
        Assert.That(bytes[copyOffset], Is.EqualTo(0x1f));
        Assert.That(BinaryPrimitives.ReadUInt16LittleEndian(bytes.AsSpan(copyOffset + 1)), Is.Zero);
        Assert.That(BinaryPrimitives.ReadUInt16LittleEndian(bytes.AsSpan(copyOffset + 3)), Is.EqualTo(1));
        if (explicitConstructor)
        {
            Assert.That(bytes[19], Is.EqualTo(0x19));
            Assert.That(BinaryPrimitives.ReadUInt16LittleEndian(bytes.AsSpan(20)), Is.Zero);
        }
    }

    [TestCase(false)]
    [TestCase(true)]
    public void AssignIfNoneSkipsTheRhsCallAndStoreForAnExistingValue(bool field)
    {
        var declaration = field ? "var item: Item = new Item();" : "var value: int = 1;";
        var target = field ? "item.value" : "value";
        var (units, logs) = GenerateSource($$"""
            namespace Test {
                public group Item { public field var value: int; }
                public func answer(): int { return 42; }
                public func main(): none { {{declaration}} {{target}} ??= [Test].answer(); }
            }
            """);
        Assert.That(logs.Any(l => l.Level >= LogLevel.Error), Is.False);
        var function = units.Single().ScopeTree.GetNodes<ArcScopeTreeFunctionNodeBase>().Single(f => f.Name == "main");
        var bytes = function.GenerationResult.GeneratedData.ToArray();
        var guardOffset = field ? 26 : 14;
        var endOffset = field ? 51 : 29;
        Assert.That(bytes[guardOffset], Is.EqualTo(0x16));
        Assert.That(bytes[guardOffset + 5], Is.EqualTo(4)); // condition_not_none
        Assert.That(BinaryPrimitives.ReadInt16LittleEndian(bytes.AsSpan(guardOffset + 3)),
            Is.EqualTo(field ? 3 : 2)); // relative instruction displacement skips the guarded body
        Assert.That(bytes[guardOffset + 6], Is.EqualTo(0x17)); // RHS pcall follows the guard
        Assert.That(bytes[endOffset], Is.EqualTo(0x14));
        Assert.That(bytes[endOffset + 1], Is.EqualTo(0x1b));
        if (field)
        {
            Assert.That(bytes[16], Is.EqualTo(0x27)); // load the current field value once
            Assert.That(BinaryPrimitives.ReadUInt16LittleEndian(bytes.AsSpan(guardOffset + 1)),
                Is.EqualTo(BinaryPrimitives.ReadUInt16LittleEndian(bytes.AsSpan(19))));
            Assert.That(bytes[endOffset - 10], Is.EqualTo(0x28)); // field store is inside the guard
        }
    }

    [TestCase("var item: Item = new Item<int>();", "constructor specialization")]
    [TestCase("var item: Item = new Item<?>();", "constructor specialization")]
    [TestCase("var value: int = [Test].answer<int>();", "function specialization")]
    [TestCase("var value: int = [Test].answer<?>();", "function specialization")]
    public void UnsupportedExplicitSpecializationProducesADiagnostic(string body, string diagnostic)
    {
        var (_, logs) = GenerateSource($$"""
            namespace Test {
                public group Item {}
                public func answer(): int { return 42; }
                public func main(): none { {{body}} }
            }
            """);
        Assert.That(logs.Any(l => l.Level == LogLevel.Error && l.FormattedMessage.Contains(diagnostic)), Is.True);
    }

    [Test]
    public void DeferredLibraryGenerationSkipsUnrequestedBodies()
    {
        using var factory = LoggerFactory.Create(_ => { });
        var logger = factory.CreateLogger<GinkgoGeneration>();
        var user = new ArcCompilationUnit(AntlrAdapter.ParseCompilationUnit(
            "namespace Test { public func main(): none {} }", logger), logger, "user");
        var library = new ArcCompilationUnit(AntlrAdapter.ParseCompilationUnit($$"""
            namespace Test {
                public func entry(): none {}
                public func leaf(): none {}
                public func unused(): none {}
            }
            """, logger), logger, "library");
        var (units, logs) = ArcGinkgoUnitGenerator.Generate([user, library],
            ArcPackageDescriptor.Default(ArcPackageType.Library), deferredUnits: [library]);
        Assert.That(logs.Any(l => l.Level >= LogLevel.Error), Is.False);
        var functions = units[1].ScopeTree.GetNodes<ArcScopeTreeFunctionNodeBase>().ToList();
        Assert.That(functions.Single(f => f.Name == "entry").GenerationResult, Is.Null);
        Assert.That(functions.Single(f => f.Name == "leaf").GenerationResult, Is.Null);
        Assert.That(functions.Single(f => f.Name == "unused").GenerationResult, Is.Null);
    }

    [Test]
    public void VariableParametersRemainAssignable()
    {
        var (_, logs) = GenerateSource("""
            namespace Test {
                public func update(var value: int): none { value = value + 1; }
            }
            """);
        Assert.That(logs.Any(l => l.Level is LogLevel.Error or LogLevel.Critical), Is.False);
    }

    [Test]
    public void NewlyConnectedExpressionOperatorsLowerToInstructions()
    {
        var (_, logs) = Generate("""
            var remainder: int = 7 % 3;
            var shifted: int = remainder << 1;
            var right: int = shifted >> 1;
            var inverted: int = right~;
            var unequal: bool = right <!> inverted;
            var negated: bool = !unequal;
            """);
        Assert.That(logs.Any(l => l.Level is LogLevel.Error or LogLevel.Critical), Is.False);
    }
}
