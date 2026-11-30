namespace Arc.Compiler.PackageGenerator.Ginkgo.Instruction;

public class ArcDataLoadArrayInstruction : ArcDataInstructionBase
{
    public override byte[] Opcode => [0x29];

    public ushort Array { get; init; }
    public ushort Index { get; init; }
    public ushort Dest { get; init; }
    public bool LastUseArray { get; init; }
    public bool LastUseIndex { get; init; }
    public bool UsageHint { get; init; }
}
