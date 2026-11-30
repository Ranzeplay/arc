namespace Arc.Compiler.PackageGenerator.Ginkgo.Instruction;

public class ArcDataStoreArrayInstruction : ArcDataInstructionBase
{
    public override byte[] Opcode => [0x2a];

    public ushort Src { get; init; }
    public ushort Array { get; init; }
    public ushort Index { get; init; }
    public bool LastUseSrc { get; init; }
    public bool LastUseArray { get; init; }
    public bool LastUseIndex { get; init; }
}
