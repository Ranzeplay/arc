namespace Arc.Compiler.PackageGenerator.Acorn.Interfaces
{
    public interface IArcConstantEncoder
    {
        IEnumerable<byte> Encode(object o);
    }
}
