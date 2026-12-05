namespace Arc.Compiler.PackageGenerator.Common.Models.Descriptors.Function
{
    public class ArcParameterDescriptor
    {
        public ArcDataDeclarationDescriptor DataType { get; set; }

        public string RawFullName { get; set; }

        public bool IsReceiver { get; set; }
    }
}
