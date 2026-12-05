using Arc.Compiler.PackageGenerator.Ginkgo.Scope;
using Arc.Compiler.PackageGenerator.Ginkgo.Transformation;

namespace Arc.Compiler.PackageGenerator.Ginkgo;

internal static class ArcGinkgoGroupLookup
{
    public static ArcScopeTreeGroupFieldNode? FindField(
        ArcFunctionGenerationContext context, ArcScopeTreeGroupNode group, string name)
    {
        return FindField(context, group, name, new HashSet<uint>());
    }

    private static ArcScopeTreeGroupFieldNode? FindField(
        ArcFunctionGenerationContext context, ArcScopeTreeGroupNode group, string name, HashSet<uint> visited)
    {
        if (!visited.Add(group.Id))
            return null;

        var field = group.Fields.FirstOrDefault(candidate => candidate.IdentifierName == name);
        if (field is not null)
            return field;

        foreach (var derivation in group.Derivations)
        {
            var baseGroup = ArcDataTypeHelper.GetDataTypeNode(context, derivation.Target.ResolvedType)?.ComplexTypeGroup;
            if (baseGroup is null)
                continue;

            field = FindField(context, baseGroup, name, visited);
            if (field is not null)
                return field;
        }

        return null;
    }
}
