using Arc.Compiler.PackageGenerator.Ginkgo.Scope;
using Arc.Compiler.PackageGenerator.Common.Models.Intermediate;
using Arc.Compiler.PackageGenerator.Common.Models.Descriptors;
using Arc.Compiler.PackageGenerator.Common.Models.Descriptors.Function;
using Arc.Compiler.SyntaxAnalyzer.Models.Components;
using Legacy = Arc.Compiler.PackageGenerator.Common.Models.Scope;

namespace Arc.Compiler.PackageGenerator.Ginkgo.Transformation;

/// <summary>Reuses resolved declarations while keeping Ginkgo symbols separate from Acorn bytecode.</summary>
public static class ArcGinkgoScopeAdapter
{
    public static ArcGinkgoUnitGenerationContext CreateContext(ArcCompilationUnitStructure structure)
    {
        var mapped = new Dictionary<Legacy.ArcScopeTreeNodeBase, ArcScopeTreeNodeBase>(ReferenceEqualityComparer.Instance);
        var tree = new ArcScopeTree();
        mapped.Add(structure.GlobalScopeTree.Root, tree.Root);
        CopyChildren(structure.GlobalScopeTree.Root, tree.Root);

        foreach (var (source, target) in mapped)
        {
            if (source is Legacy.ArcScopeTreeDataTypeNode oldType && target is ArcScopeTreeDataTypeNode type)
            {
                if (oldType.ComplexTypeGroup is not null && mapped.TryGetValue(oldType.ComplexTypeGroup, out var group))
                    type.ComplexTypeGroup = (ArcScopeTreeGroupNode)group;
                if (oldType.EnumType is not null && mapped.TryGetValue(oldType.EnumType, out var enumeration))
                    type.EnumType = (ArcScopeTreeEnumNode)enumeration;
                // Primitive type IDs are part of the existing language contract.
                if (oldType.IsInternal) type.Id = checked((uint)oldType.Id);
            }
            if (source is Legacy.ArcScopeTreeFunctionNodeBase oldFunction && target is ArcScopeTreeFunctionNodeBase function)
            {
                function.Parameters = oldFunction.Parameters.Select(parameter => new ArcParameterDescriptor
                {
                    RawFullName = parameter.RawFullName,
                    IsReceiver = parameter.IsReceiver,
                    DataType = CopyDeclaration(parameter.DataType, parameter.DataType.SyntaxTree)
                }).ToArray();
                function.ReturnValueType = oldFunction.ReturnValueType;
                function.Accessibility = oldFunction.Accessibility;
                function.Annotations = oldFunction.Annotations;
            }
            if (source is Legacy.ArcScopeTreeAnnotationNode oldAnnotation && target is ArcScopeTreeAnnotationNode annotation)
                annotation.TargetGroup = (ArcScopeTreeGroupNode)mapped[oldAnnotation.TargetGroup];
        }

        // Resolve annotation identities before using them as dictionary keys.
        foreach (var (source, target) in mapped)
        {
            if (source is Legacy.ArcScopeTreeGroupNode oldGroup && target is ArcScopeTreeGroupNode targetGroup)
                foreach (var (key, arguments) in oldGroup.Annotations)
                    targetGroup.Annotations.Add((ArcScopeTreeAnnotationNode)mapped[key], arguments);
        }
        // FlattenedNodes deduplicates IDs, so inspect the mapped nodes instead.
        if (mapped.Values.GroupBy(n => n.Id).Any(g => g.Count() > 1))
            throw new InvalidOperationException("Ginkgo symbol ID collision");

        var functionsBySyntax = new Dictionary<object, Dictionary<string, ArcScopeTreeFunctionNodeBase>>(
            ReferenceEqualityComparer.Instance);
        foreach (var (source, target) in mapped)
        {
            if (source is Legacy.ArcScopeTreeFunctionNodeBase sourceFunction &&
                target is ArcScopeTreeFunctionNodeBase targetFunction &&
                GetSyntax(sourceFunction) is { } syntax)
            {
                if (!functionsBySyntax.TryGetValue(syntax, out var functionsBySignature))
                {
                    functionsBySignature = new Dictionary<string, ArcScopeTreeFunctionNodeBase>();
                    functionsBySyntax.Add(syntax, functionsBySignature);
                }
                functionsBySignature.TryAdd(targetFunction.Signature, targetFunction);
            }
        }

        return new ArcGinkgoUnitGenerationContext
        {
            ScopeTree = tree, CompilationUnit = structure.CompilationUnit,
            LinkedNamespaces = structure.LinkedNamespaces.Select(n => tree.GetNamespaceByName(
                string.Join("::", NamespacePath(n)))).OfType<ArcScopeTreeNamespaceNode>(),
            FunctionsBySyntax = functionsBySyntax.ToDictionary(
                pair => pair.Key,
                pair => (IReadOnlyDictionary<string, ArcScopeTreeFunctionNodeBase>)pair.Value,
                ReferenceEqualityComparer.Instance),
            FunctionSignatures = tree.GetNodes<ArcScopeTreeFunctionNodeBase>()
                .Select(function => function.Signature).ToHashSet()
        };

        static IEnumerable<string> NamespacePath(Legacy.ArcScopeTreeNamespaceNode node)
            => node.GetAncestors().OfType<Legacy.ArcScopeTreeNamespaceNode>().Reverse().Select(n => n.Name);

        static object? GetSyntax(Legacy.ArcScopeTreeFunctionNodeBase function) => function switch
        {
            Legacy.ArcScopeTreeIndividualFunctionNode node => node.SyntaxTree,
            Legacy.ArcScopeTreeGroupFunctionNode node => node.SyntaxTree,
            Legacy.ArcScopeTreeLifecycleFunctionNode node => node.SyntaxTree,
            _ => null
        };

        static ArcDataDeclarationDescriptor CopyDeclaration(ArcDataDeclarationDescriptor declaration,
            ArcDataDeclarator? syntax) => new()
        {
            Type = declaration.Type,
            Dimension = declaration.Dimension,
            AllowNone = declaration.AllowNone,
            Mutability = syntax?.Mutability ?? declaration.Mutability,
            SyntaxTree = syntax!
        };

        void CopyChildren(Legacy.ArcScopeTreeNodeBase parent, ArcScopeTreeNodeBase destination)
        {
            foreach (var child in parent.Children)
            {
                ArcScopeTreeNodeBase? copy = child switch
                {
                    Legacy.ArcScopeTreeNamespaceNode n => new ArcScopeTreeNamespaceNode(n.Name),
                    Legacy.ArcScopeTreeDataTypeNode n => new ArcScopeTreeDataTypeNode(n.ArcDataTypeType, n.DataType, n.ShortName)
                        { IsInternal = n.IsInternal },
                    Legacy.ArcScopeTreeGroupNode n => new ArcScopeTreeGroupNode
                        { SyntaxTree = n.SyntaxTree, ShortName = n.ShortName, Accessibility = n.Accessibility, Derivations = n.Derivations },
                    Legacy.ArcScopeTreeIndividualFunctionNode n => new ArcScopeTreeIndividualFunctionNode { SyntaxTree = n.SyntaxTree },
                    Legacy.ArcScopeTreeGroupFunctionNode n => new ArcScopeTreeGroupFunctionNode { SyntaxTree = n.SyntaxTree },
                    Legacy.ArcScopeTreeLifecycleFunctionNode n => new ArcScopeTreeLifecycleFunctionNode { SyntaxTree = n.SyntaxTree },
                    Legacy.ArcScopeTreeGroupFieldNode n => new ArcScopeTreeGroupFieldNode
                        { DataType = CopyDeclaration(n.DataType,
                            (parent as Legacy.ArcScopeTreeGroupNode)?.SyntaxTree.Fields
                                .FirstOrDefault(f => f.DataDeclarator.Identifier.Name == n.IdentifierName)?.DataDeclarator),
                            Accessibility = n.Accessibility, IdentifierName = n.IdentifierName, Annotations = n.Annotations },
                    Legacy.ArcScopeTreeEnumNode n => new ArcScopeTreeEnumNode { SyntaxTree = n.SyntaxTree, Annotations = n.Annotations },
                    Legacy.ArcScopeTreeEnumMemberNode n => new ArcScopeTreeEnumMemberNode { SyntaxTree = n.SyntaxTree, Annotations = n.Annotations },
                    Legacy.ArcScopeTreeGenericTypeNode n => new ArcScopeTreeGenericTypeNode
                        { Identifier = n.Identifier, ConstraintType = n.ConstraintType },
                    Legacy.ArcScopeTreeAnnotationNode n => new ArcScopeTreeAnnotationNode { TargetGroup = null! },
                    _ => null
                };
                if (copy is null) continue;
                destination.AddChild(copy);
                mapped.Add(child, copy);
                CopyChildren(child, copy);
            }
        }
    }
}
